use std::collections::{HashMap, HashSet};
use std::fmt;

use laravel::db;
use laravel::model::{create, row, update};
use laravel::time::civil::Date;

use crate::config::pihps::Pihps;
use crate::models::{Commodity, MarketType, PriceSnapshot, Region, SnapshotStatus};
use crate::services::pihps::PihpsClient;
use crate::support::pihps::{self, CommodityId, ParsedPrice, Suspect};

const UPSERT_CHUNK: usize = 1_000;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("PIHPS answered with HTTP {0}")]
    HttpStatus(i32),
}

/// An imported snapshot and the suspect prices it stored, which users won't see.
#[derive(Debug)]
pub struct Import {
    pub snapshot: PriceSnapshot,
    pub suspects: Vec<SuspectPrice>,
}

#[derive(Debug)]
pub struct SuspectPrice {
    pub commodity: String,
    pub date: Date,
    pub trusted: i64,
    pub price_rupiah: i64,
}

impl fmt::Display for SuspectPrice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} on {}: Rp{} after Rp{}",
            self.commodity, self.date, self.price_rupiah, self.trusted
        )
    }
}

pub struct ReferenceCounts {
    pub commodities: usize,
    pub regions: usize,
}

/// Fetches one region's prices for `start..=end`, keeping the raw reply as a snapshot, then
/// imports it. A failure marks the snapshot failed with the reason and returns the error.
pub async fn import(region: &Region, market_type: MarketType, start: Date, end: Date) -> laravel::Result<Import> {
    let pihps = laravel::resolve::<PihpsClient>().await?;
    let fetched_at = laravel::now();

    let (http_status, body, fetch_error) = match pihps.grid(region, market_type, start, end).await {
        Ok(response) => (i32::from(response.status), response.body, None),
        Err(error) => (0, String::new(), Some(error)),
    };

    let snapshot = create!(PriceSnapshot {
        region_id: region.id,
        market_type: market_type.code(),
        start_date: start,
        end_date: end,
        http_status,
        body,
        status: SnapshotStatus::Failed,
        error: fetch_error
            .as_ref()
            .map_or_else(|| "the import didn't finish".to_owned(), ToString::to_string),
        rows_imported: 0,
        fetched_at,
    })
    .await?;

    if let Some(error) = fetch_error {
        return Err(error);
    }

    reparse(snapshot).await
}

/// Imports a snapshot's stored body again, such as after fixing the parser.
pub async fn reparse(mut snapshot: PriceSnapshot) -> laravel::Result<Import> {
    let imported = db::transaction(async |_| {
        let (rows_imported, suspects) = store(&snapshot).await?;

        let mut imported = snapshot.clone();
        update!(imported {
            status: SnapshotStatus::Imported,
            error: None::<String>,
            rows_imported,
        })
        .await?;

        Ok(Import {
            snapshot: imported,
            suspects,
        })
    })
    .await;

    match imported {
        Ok(imported) => Ok(imported),
        Err(error) => {
            update!(snapshot {
                status: SnapshotStatus::Failed,
                error: error.to_string(),
                rows_imported: 0,
            })
            .await?;

            Err(error)
        }
    }
}

/// Refreshes commodities and regions from PIHPS's reference lists.
pub async fn sync_reference() -> laravel::Result<ReferenceCounts> {
    let pihps = laravel::resolve::<PihpsClient>().await?;

    let entries = pihps.commodities().await?;
    let categories: HashMap<&str, &str> = entries
        .iter()
        .filter(|entry| entry.id.starts_with("cat_"))
        .map(|entry| (entry.id.as_str(), entry.name.trim()))
        .collect();

    let commodities: Vec<_> = entries
        .iter()
        .filter_map(|entry| {
            let id: i64 = entry.id.strip_prefix("com_")?.parse().ok()?;
            let category_name = entry
                .cat_id
                .as_deref()
                .and_then(|cat_id| categories.get(cat_id))
                .copied()
                .unwrap_or_default();

            Some(row!(Commodity {
                id,
                category_name,
                name: entry.name.trim(),
                unit: entry.denomination.trim(),
                sort: entry.sort,
            }))
        })
        .collect();
    let commodity_count = commodities.len();

    Commodity::upsert(
        commodities,
        [Commodity::id],
        (
            Commodity::category_name,
            Commodity::name,
            Commodity::unit,
            Commodity::sort,
        ),
    )
    .await?;

    let mut regions = Vec::new();

    for province in pihps.provinces().await? {
        for regency in pihps.regencies(province.id).await? {
            regions.push(row!(Region {
                id: regency.id,
                province_id: i32::try_from(province.id)?,
                province_name: province.name.trim(),
                name: regency.name.trim(),
            }));
        }
    }
    let region_count = regions.len();

    Region::upsert(
        regions,
        [Region::id],
        (Region::province_id, Region::province_name, Region::name),
    )
    .await?;

    Ok(ReferenceCounts {
        commodities: commodity_count,
        regions: region_count,
    })
}

async fn store(snapshot: &PriceSnapshot) -> laravel::Result<(i32, Vec<SuspectPrice>)> {
    if snapshot.http_status != 200 {
        return Err(ImportError::HttpStatus(snapshot.http_status).into());
    }

    let commodities: HashMap<String, CommodityId> = Commodity::all()
        .await?
        .into_iter()
        .map(|commodity| (commodity.name, commodity.id))
        .collect();

    let prices = pihps::parse_grid(&snapshot.body, &commodities)?;
    let trusted = trusted_prices(snapshot).await?;
    let ratio = laravel::config().section::<Pihps>().suspect_ratio;
    let suspects = pihps::suspects(&prices, &trusted, ratio);
    let suspect_keys: HashSet<_> = suspects
        .iter()
        .map(|suspect| (suspect.commodity_id, suspect.date))
        .collect();

    for chunk in prices.chunks(UPSERT_CHUNK) {
        upsert(snapshot, chunk, &suspect_keys).await?;
    }

    Ok((i32::try_from(prices.len())?, describe(suspects, &commodities)))
}

/// Writes the snapshot's prices, keeping any stored price that came from a newer snapshot so
/// replaying an old snapshot can't undo BI's later revisions.
async fn upsert(
    snapshot: &PriceSnapshot,
    prices: &[ParsedPrice],
    suspects: &HashSet<(CommodityId, Date)>,
) -> laravel::Result<()> {
    struct Row {
        commodity_id: CommodityId,
        date: Date,
        price_rupiah: i64,
        is_suspect: bool,
    }

    let rows: Vec<Row> = prices
        .iter()
        .map(|price| Row {
            commodity_id: price.commodity_id,
            date: price.date,
            price_rupiah: price.price_rupiah,
            is_suspect: suspects.contains(&(price.commodity_id, price.date)),
        })
        .collect();
    let (region_id, market_type, snapshot_id) = (snapshot.region_id, snapshot.market_type, snapshot.id);
    let now = laravel::now().timestamp();

    db::query!(
        "INSERT INTO prices (region_id, commodity_id, market_type, date, price_rupiah, is_suspect, snapshot_id, created_at, updated_at)
         SELECT {region_id}, incoming.commodity_id, {market_type}, incoming.date, incoming.price_rupiah, incoming.is_suspect, {snapshot_id}, {now}, {now}
         FROM (VALUES {...rows(commodity_id, date, price_rupiah, is_suspect)}) AS incoming (commodity_id, date, price_rupiah, is_suspect)
         ON CONFLICT (region_id, commodity_id, market_type, date) DO UPDATE
         SET price_rupiah = EXCLUDED.price_rupiah, is_suspect = EXCLUDED.is_suspect, snapshot_id = EXCLUDED.snapshot_id,
             updated_at = EXCLUDED.updated_at
         WHERE prices.snapshot_id <= EXCLUDED.snapshot_id"
    )
    .insert()
    .await?;

    Ok(())
}

/// Each commodity's latest non-suspect price before the snapshot's window, in the same series.
async fn trusted_prices(snapshot: &PriceSnapshot) -> laravel::Result<HashMap<CommodityId, i64>> {
    #[derive(db::FromRow)]
    struct Latest {
        commodity_id: i64,
        price_rupiah: i64,
    }

    let (region_id, market_type, start) = (snapshot.region_id, snapshot.market_type, snapshot.start_date);

    let latest = db::query!(
        "SELECT DISTINCT ON (commodity_id) commodity_id, price_rupiah FROM reported_prices
         WHERE region_id = {region_id} AND market_type = {market_type} AND date < {start}
         ORDER BY commodity_id, date DESC"
    )
    .select_as::<Latest>()
    .await?;

    Ok(latest
        .into_iter()
        .map(|row| (row.commodity_id, row.price_rupiah))
        .collect())
}

fn describe(suspects: Vec<Suspect>, commodities: &HashMap<String, CommodityId>) -> Vec<SuspectPrice> {
    let names: HashMap<CommodityId, &str> = commodities.iter().map(|(name, id)| (*id, name.as_str())).collect();

    suspects
        .into_iter()
        .map(|suspect| SuspectPrice {
            commodity: names
                .get(&suspect.commodity_id)
                .copied()
                .unwrap_or("unknown commodity")
                .to_owned(),
            date: suspect.date,
            trusted: suspect.trusted,
            price_rupiah: suspect.price_rupiah,
        })
        .collect()
}

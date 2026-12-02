#![allow(dead_code)]

use app::models::{AlertRule, Commodity, MarketType, Price, PriceSnapshot, Region, SnapshotStatus, User, WatchItem};
use laravel::model::{create, row};
use laravel::time::civil::{Date, date};

pub async fn jakarta_pusat() -> laravel::Result<Region> {
    create!(Region {
        id: 34,
        province_id: 13,
        province_name: "DKI Jakarta",
        name: "Kota Jakarta Pusat",
    })
    .await
}

pub async fn commodity(id: i64, name: &str) -> laravel::Result<Commodity> {
    create!(Commodity {
        id,
        category_name: name,
        name,
        unit: "kg",
        sort: id as i32,
    })
    .await
}

/// Six weekday trading days ending Tuesday 1 December 2026.
pub const DAYS: [Date; 6] = [
    date(2026, 11, 24),
    date(2026, 11, 25),
    date(2026, 11, 26),
    date(2026, 11, 27),
    date(2026, 11, 30),
    date(2026, 12, 1),
];

/// Stores one price per day in `DAYS`, oldest first.
pub async fn record(region: &Region, commodity: &Commodity, prices: [i64; 6]) -> laravel::Result<()> {
    let snapshot = create!(PriceSnapshot {
        region_id: region.id,
        market_type: MarketType::Traditional.code(),
        start_date: DAYS[0],
        end_date: DAYS[5],
        http_status: 200,
        body: "",
        status: SnapshotStatus::Imported,
        rows_imported: 0,
        fetched_at: laravel::now(),
    })
    .await?;

    Price::insert(DAYS.iter().zip(prices).map(|(&date, price_rupiah)| {
        row!(Price {
            region_id: region.id,
            commodity_id: commodity.id,
            market_type: MarketType::Traditional.code(),
            date,
            price_rupiah,
            snapshot_id: snapshot.id,
        })
    }))
    .await?;

    Ok(())
}

/// Watches the commodity in the region with the default rule, as adding it from a page does.
pub async fn watch(user: &User, region: &Region, commodity: &Commodity) -> laravel::Result<(WatchItem, AlertRule)> {
    let watch_item = create!(WatchItem {
        user_id: user.id,
        region_id: region.id,
        commodity_id: commodity.id,
    })
    .await?;
    let rule = AlertRule::create_default(&watch_item).await?;

    Ok((watch_item, rule))
}

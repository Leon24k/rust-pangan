use laravel::config::Section;
use laravel::console::{Console, command};
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::actions;
use crate::config::pihps::Pihps;
use crate::models::Region;

/// One request per ~3 months keeps each PIHPS response around 50KB...
const CHUNK_MONTHS: i64 = 3;

/// Import historical PIHPS prices, one region and ~3 months per request.
#[command("prices:backfill")]
async fn backfill(
    /// The first date to import, as YYYY-MM-DD.
    #[arg(long)]
    from: Date,
    /// The last date to import, as YYYY-MM-DD.
    #[arg(long)]
    to: Date,
    /// Import only this PIHPS regency ID instead of every region.
    #[arg(long)]
    region: Option<i64>,
    pihps: Section<Pihps>,
    console: &mut Console,
) -> laravel::Result<u8> {
    if from > to {
        console.error("`--from` must be on or before `--to`.");

        return Ok(1);
    }

    let regions = match region {
        Some(id) => vec![Region::find_or_fail(id).await?],
        None => Region::query().order_by(Region::id.asc()).get().await?,
    };

    let mut failed = 0;

    for region in &regions {
        for &market_type in &pihps.market_types.0 {
            for (start, end) in chunks(from, to) {
                let label = format!("{} · {market_type} · {start}..{end}", region.name);

                match actions::prices::import(region, market_type, start, end).await {
                    Ok(import) => {
                        console.info(format!(
                            "{label}: {} prices (snapshot #{})",
                            import.snapshot.rows_imported, import.snapshot.id
                        ));

                        for suspect in &import.suspects {
                            console.warn(format!("{label}: suspect price {suspect}"));
                        }
                    }
                    Err(error) => {
                        failed += 1;
                        console.error(format!("{label}: {error}"));
                    }
                }
            }
        }
    }

    if failed > 0 {
        console.error(format!(
            "{failed} requests failed; replay them with `prices:reparse --failed` once fixed."
        ));

        return Ok(1);
    }

    console.success("Backfill finished.");

    Ok(0)
}

fn chunks(from: Date, to: Date) -> Vec<(Date, Date)> {
    let mut chunks = Vec::new();
    let mut start = from;

    while start <= to {
        let end = start.plus(CHUNK_MONTHS.months()).minus(1.day()).min(to);
        chunks.push((start, end));
        start = end.plus(1.day());
    }

    chunks
}

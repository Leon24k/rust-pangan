use laravel::console::{Console, command};
use laravel::time::civil::Date;

use crate::actions;
use crate::models::{MarketType, Price, Region};

/// Run a region's alert rules against its prices now, as the daily import does after it stores them.
#[command("alerts:evaluate")]
async fn evaluate(
    /// The PIHPS regency ID to evaluate.
    #[arg(long)]
    region: i64,
    /// The price date to evaluate, as YYYY-MM-DD; defaults to the region's latest date with prices.
    #[arg(long)]
    date: Option<Date>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let region = Region::find_or_fail(region).await?;
    let market_type = MarketType::Traditional;

    let Some(date) = date.or(Price::latest_reported_date(region.id, market_type).await?) else {
        console.error(format!("{} has no prices yet.", region.name));

        return Ok(1);
    };

    let evaluation = actions::alerts::evaluate(region.id, market_type, date).await?;

    console.info(format!(
        "{} on {date}: {} rules fired, {} rearmed, alerts queued for {} users.",
        region.name, evaluation.fired, evaluation.rearmed, evaluation.notified_users
    ));

    Ok(0)
}

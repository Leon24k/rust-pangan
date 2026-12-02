use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::models::{Commodity, MarketType, Price, Region, User, WatchItem};
use crate::support::prices;

const HISTORY_MONTHS: i32 = 6;
const MONTH: usize = 20;

/// One commodity's traditional-market price history in a city.
pub async fn show(auth: Auth<User>, region: Region, commodity: Commodity) -> laravel::Result<Page> {
    let series = Price::history(region.id, commodity.id, MarketType::Traditional, HISTORY_MONTHS).await?;
    let watch_item = WatchItem::watched_in(auth.user().await?.as_ref(), region.id, MarketType::Traditional)
        .await?
        .into_iter()
        .find(|item| item.commodity_id == commodity.id);

    let latest_date = series.points().last().map(|point| point.date);
    let weekly_change = prices::change_over(&series, prices::WEEK);
    let monthly_change = prices::change_over(&series, MONTH);
    let points = series.points();

    Ok(inertia::render(
        "Regions/Commodities/Show",
        props! { region, commodity, points, latest_date, weekly_change, monthly_change, watch_item },
    ))
}

use laravel::auth::Auth;
use laravel::cookie::Cookie;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::url;
use serde::Serialize;

use crate::models::{Commodity, MarketType, Price, Region, User, WatchItem};
use crate::support::prices::{self, Change};

const REGION_COOKIE: &str = "region";
const DEFAULT_REGION: i64 = 34;
const RECENT_TRADING_DAYS: i64 = 30;

#[laravel::query]
pub struct PriceFilters {
    region: Option<i64>,
}

#[derive(Serialize)]
struct CommodityPrice {
    commodity: Commodity,
    latest: Option<LatestPrice>,
    weekly_change: Option<Change>,
}

#[derive(Serialize)]
struct LatestPrice {
    date: Date,
    price_rupiah: i64,
}

/// Today's traditional-market prices in the visitor's city, remembered between visits.
pub async fn index(
    auth: Auth<User>,
    Query(filters): Query<PriceFilters>,
    request: Request,
) -> laravel::Result<Response> {
    let region = chosen_region(filters.region, request.cookie(REGION_COOKIE)).await?;
    let regions = Region::query()
        .order_by(Region::province_name)
        .order_by(Region::name)
        .get()
        .await?;
    let commodities = Commodity::query().order_by(Commodity::sort).get().await?;
    let latest = Price::latest_by_commodity(region.id, MarketType::Traditional).await?;
    let recent = Price::recent_series(region.id, MarketType::Traditional, RECENT_TRADING_DAYS).await?;
    let watched = WatchItem::watched_in(auth.user().await?.as_ref(), region.id, MarketType::Traditional).await?;

    let latest_date = latest.values().map(|&(date, _)| date).max();
    let prices: Vec<CommodityPrice> = commodities
        .into_iter()
        .map(|commodity| CommodityPrice {
            latest: latest
                .get(&commodity.id)
                .map(|&(date, price_rupiah)| LatestPrice { date, price_rupiah }),
            weekly_change: recent
                .get(&commodity.id)
                .and_then(|series| prices::change_over(series, prices::WEEK)),
            commodity,
        })
        .collect();
    let remembered = Cookie::new(REGION_COOKIE, region.id.to_string()).forever();

    Ok(
        inertia::render("Prices/Index", props! { region, regions, prices, latest_date, watched })
            .with_cookie(remembered),
    )
}

/// The absolute link to one city's board, for emails and chat messages. `route!` and `url::to`
/// write the root without its `/`, which leaves `http://host?region=34`...
pub fn board_url(region_id: i64) -> String {
    format!("{}/?region={region_id}", url::to("/").trim_end_matches('/'))
}

/// The city asked for, else the one remembered from the last visit, else Jakarta Pusat.
async fn chosen_region(requested: Option<i64>, remembered: Option<String>) -> laravel::Result<Region> {
    let remembered = remembered.and_then(|id| id.parse().ok());

    for id in [requested, remembered].into_iter().flatten() {
        if let Some(region) = Region::find(id).await? {
            return Ok(region);
        }
    }

    Region::find(DEFAULT_REGION).await?.or_abort(404)
}

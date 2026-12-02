pub mod alert_rules;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{AlertRule, Commodity, MarketType, Price, Region, User, WatchItem, WatchItemPolicy};
use crate::support::pihps::CommodityId;
use crate::support::prices::{self, Change, Series};

const RECENT_TRADING_DAYS: i64 = 30;

#[laravel::input]
#[validate(authenticated)]
pub struct NewWatchItem {
    #[validate(required, exists(Region::id))]
    region_id: i64,
    #[validate(required, exists(Commodity::id))]
    commodity_id: i64,
}

#[derive(Serialize)]
struct WatchedPrice {
    id: i64,
    region: Region,
    commodity: Commodity,
    latest: Option<LatestPrice>,
    weekly_change: Option<Change>,
    alert_rules: Vec<AlertRule>,
}

#[derive(Serialize)]
struct LatestPrice {
    date: Date,
    price_rupiah: i64,
}

struct Market {
    latest: HashMap<CommodityId, (Date, i64)>,
    recent: HashMap<CommodityId, Series>,
}

/// The user's watched commodities with each one's latest price and weekly change.
#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut items = WatchItem::query()
        .filter(WatchItem::is_owned_by(&user))
        .with((WatchItem::region, WatchItem::commodity, WatchItem::alert_rules))
        .get()
        .await?;
    items.sort_by(|a, b| (&a.region.name, a.commodity.sort).cmp(&(&b.region.name, b.commodity.sort)));

    let mut markets: HashMap<(i64, i16), Market> = HashMap::new();
    for item in &items {
        if let Entry::Vacant(entry) = markets.entry((item.region_id, item.market_type)) {
            entry.insert(market(item.region_id, item.market_type).await?);
        }
    }

    let watch_items: Vec<WatchedPrice> = items
        .into_iter()
        .map(|item| {
            let market = &markets[&(item.region_id, item.market_type)];
            let mut alert_rules = item.alert_rules.to_vec();
            alert_rules.sort_by_key(|rule| rule.id);

            WatchedPrice {
                id: item.id,
                latest: market
                    .latest
                    .get(&item.commodity_id)
                    .map(|&(date, price_rupiah)| LatestPrice { date, price_rupiah }),
                weekly_change: market
                    .recent
                    .get(&item.commodity_id)
                    .and_then(|series| prices::change_over(series, prices::WEEK)),
                region: (*item.region).clone(),
                commodity: (*item.commodity).clone(),
                alert_rules,
            }
        })
        .collect();

    Ok(inertia::render("WatchItems/Index", props! { watch_items }))
}

/// Watches a commodity in a city with the default alert rule; watching it again changes nothing.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewWatchItem>,
) -> laravel::Result<Redirect> {
    let created = db::transaction(async |_| {
        let watch_item = create!(WatchItem {
            user_id: user.id,
            region_id: input.region_id,
            commodity_id: input.commodity_id,
        })
        .await?;

        AlertRule::create_default(&watch_item).await
    })
    .await;

    match created {
        Ok(_) => {}
        Err(error) if db::is_unique_violation(&error) => {}
        Err(error) => return Err(error),
    }

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, watch_item: WatchItem) -> laravel::Result<Redirect> {
    user.authorize(WatchItemPolicy::delete, &watch_item).await?;

    watch_item.delete().await?;

    Ok(Redirect::back())
}

/// One region's latest prices and recent series, shared by every item watched there.
async fn market(region_id: i64, market_type: i16) -> laravel::Result<Market> {
    let market_type = MarketType::from_code(market_type)
        .ok_or_else(|| laravel::Error::msg(format!("watch items hold an unknown market type {market_type}")))?;

    Ok(Market {
        latest: Price::latest_by_commodity(region_id, market_type).await?,
        recent: Price::recent_series(region_id, market_type, RECENT_TRADING_DAYS).await?,
    })
}

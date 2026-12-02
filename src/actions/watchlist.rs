use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::time::civil::Date;
use serde::Serialize;

use crate::models::{AlertRule, Commodity, MarketType, Price, Region, User, WatchItem};
use crate::support::pihps::CommodityId;
use crate::support::prices::{self, Change, Series};

const RECENT_TRADING_DAYS: i64 = 30;

/// One watched commodity with its latest price and change over the last week of trading.
#[derive(Serialize)]
pub struct WatchedPrice {
    pub id: i64,
    pub region: Region,
    pub commodity: Commodity,
    pub latest: Option<LatestPrice>,
    pub weekly_change: Option<Change>,
    pub alert_rules: Vec<AlertRule>,
}

#[derive(Serialize)]
pub struct LatestPrice {
    pub date: Date,
    pub price_rupiah: i64,
}

struct Market {
    latest: HashMap<CommodityId, (Date, i64)>,
    recent: HashMap<CommodityId, Series>,
}

/// The user's watched commodities priced, sorted by city name and then PIHPS's own order.
pub async fn priced(user: &User) -> laravel::Result<Vec<WatchedPrice>> {
    let mut items = WatchItem::query()
        .filter(WatchItem::is_owned_by(user))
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

    Ok(items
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
        .collect())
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

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use laravel::db;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use serde::{Deserialize, Serialize};

use crate::models::{Commodity, PriceSnapshot, Region};
use crate::support::pihps::CommodityId;
use crate::support::prices::{Point, Series};

/// A stored PIHPS price. Suspect prices are kept for the record but hidden from users, so the
/// readers below query the `reported_prices` view, which leaves them out.
#[model]
pub struct Price {
    pub id: i64,
    pub region_id: i64,
    pub commodity_id: i64,
    pub market_type: i16,
    pub date: Date,
    pub price_rupiah: i64,
    pub snapshot_id: i64,
    #[default]
    pub is_suspect: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub region: BelongsTo<Region>,
    #[belongs_to]
    pub commodity: BelongsTo<Commodity>,
    #[belongs_to]
    pub snapshot: BelongsTo<PriceSnapshot>,
}

impl Price {
    /// Each commodity's most recent price in one region's market, however old.
    pub async fn latest_by_commodity(
        region_id: i64,
        market_type: MarketType,
    ) -> laravel::Result<HashMap<CommodityId, (Date, i64)>> {
        let market_type = market_type.code();

        let latest = db::query!(
            "SELECT DISTINCT ON (commodity_id) commodity_id, date, price_rupiah FROM reported_prices
             WHERE region_id = {region_id} AND market_type = {market_type}
             ORDER BY commodity_id, date DESC"
        )
        .select_as::<DatedPrice>()
        .await?;

        Ok(latest
            .into_iter()
            .map(|row| (row.commodity_id, (row.date, row.price_rupiah)))
            .collect())
    }

    /// The region's latest date with a reported price.
    pub async fn latest_reported_date(region_id: i64, market_type: MarketType) -> laravel::Result<Option<Date>> {
        Price::query()
            .filter(
                Price::region_id.eq(region_id)
                    & Price::market_type.eq(market_type.code())
                    & Price::is_suspect.eq(false),
            )
            .max(Price::date)
            .await
    }

    /// Each commodity's series over the region's last `trading_days` trading days.
    pub async fn recent_series(
        region_id: i64,
        market_type: MarketType,
        trading_days: i64,
    ) -> laravel::Result<HashMap<CommodityId, Series>> {
        Self::series_until(region_id, market_type, Date::MAX, trading_days).await
    }

    /// Each commodity's series over the region's last `trading_days` trading days up to `until`.
    pub async fn series_until(
        region_id: i64,
        market_type: MarketType,
        until: Date,
        trading_days: i64,
    ) -> laravel::Result<HashMap<CommodityId, Series>> {
        let market_type = market_type.code();

        let rows = db::query!(
            "SELECT commodity_id, date, price_rupiah FROM reported_prices
             WHERE region_id = {region_id} AND market_type = {market_type} AND date <= {until} AND date >= (
                 SELECT min(date) FROM (
                     SELECT DISTINCT date FROM reported_prices
                     WHERE region_id = {region_id} AND market_type = {market_type} AND date <= {until}
                     ORDER BY date DESC LIMIT {trading_days}
                 ) AS recent
             )"
        )
        .select_as::<DatedPrice>()
        .await?;

        let mut days: Vec<Date> = rows.iter().map(|row| row.date).collect();
        days.sort_unstable();
        days.dedup();

        let mut prices: HashMap<CommodityId, HashMap<Date, i64>> = HashMap::new();
        for row in rows {
            prices
                .entry(row.commodity_id)
                .or_default()
                .insert(row.date, row.price_rupiah);
        }

        Ok(prices
            .into_iter()
            .map(|(commodity_id, prices)| (commodity_id, Series::over(&days, &prices)))
            .collect())
    }

    /// One commodity's series over the region's trading days in the `months` up to the region's
    /// latest data.
    pub async fn history(
        region_id: i64,
        commodity_id: CommodityId,
        market_type: MarketType,
        months: i32,
    ) -> laravel::Result<Series> {
        #[derive(db::FromRow)]
        struct Day {
            date: Date,
            price_rupiah: Option<i64>,
        }

        let market_type = market_type.code();

        let days = db::query!(
            "SELECT days.date, reported.price_rupiah FROM (
                 SELECT DISTINCT date FROM reported_prices
                 WHERE region_id = {region_id} AND market_type = {market_type} AND date > (
                     SELECT max(date) FROM reported_prices
                     WHERE region_id = {region_id} AND market_type = {market_type}
                 ) - make_interval(months => {months})
             ) AS days
             LEFT JOIN reported_prices AS reported ON reported.region_id = {region_id}
                 AND reported.commodity_id = {commodity_id} AND reported.market_type = {market_type}
                 AND reported.date = days.date"
        )
        .select_as::<Day>()
        .await?;

        Ok(Series::new(
            days.into_iter()
                .map(|day| Point {
                    date: day.date,
                    price_rupiah: day.price_rupiah,
                })
                .collect(),
        ))
    }
}

#[derive(db::FromRow)]
struct DatedPrice {
    commodity_id: i64,
    date: Date,
    price_rupiah: i64,
}

/// PIHPS's `price_type_id`, stored as its number in `market_type` columns...
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MarketType {
    Traditional = 1,
    Modern = 2,
    Wholesale = 3,
    Producer = 4,
}

impl MarketType {
    pub fn code(self) -> i16 {
        self as i16
    }

    pub fn from_code(code: i16) -> Option<Self> {
        match code {
            1 => Some(Self::Traditional),
            2 => Some(Self::Modern),
            3 => Some(Self::Wholesale),
            4 => Some(Self::Producer),
            _ => None,
        }
    }
}

impl fmt::Display for MarketType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Traditional => "Pasar Tradisional",
            Self::Modern => "Pasar Modern",
            Self::Wholesale => "Pedagang Besar",
            Self::Producer => "Produsen",
        };

        f.write_str(name)
    }
}

#[derive(Debug, thiserror::Error)]
#[error("`{0}` is not a PIHPS market type (expected 1, 2, 3, or 4)")]
pub struct UnknownMarketType(String);

impl FromStr for MarketType {
    type Err = UnknownMarketType;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value
            .trim()
            .parse()
            .ok()
            .and_then(Self::from_code)
            .ok_or_else(|| UnknownMarketType(value.to_owned()))
    }
}

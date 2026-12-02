use std::fmt;
use std::str::FromStr;

use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{Commodity, PriceSnapshot, Region};

#[model]
pub struct Price {
    pub id: i64,
    pub region_id: i64,
    pub commodity_id: i64,
    pub market_type: i16,
    pub date: Date,
    pub price_rupiah: i64,
    pub snapshot_id: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub region: BelongsTo<Region>,
    #[belongs_to]
    pub commodity: BelongsTo<Commodity>,
    #[belongs_to]
    pub snapshot: BelongsTo<PriceSnapshot>,
}

/// PIHPS's `price_type_id`, stored as its number in `market_type` columns...
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

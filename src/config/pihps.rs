use std::str::FromStr;

use laravel::config::Section;
use laravel::time::ExactDuration;

use crate::models::{MarketType, UnknownMarketType};

#[derive(Debug, Clone, Section)]
pub struct Pihps {
    /// The `TabelHarga` endpoint that serves PIHPS's JSON.
    #[env("PIHPS_BASE_URL", default = "https://www.bi.go.id/hargapangan/WebSite/TabelHarga")]
    pub base_url: String,

    #[env(
        "PIHPS_USER_AGENT",
        default = "HargaPanganWatcher/0.1 (food price alerts for warung owners)"
    )]
    pub user_agent: String,

    /// The least time between two requests to BI.
    #[env("PIHPS_REQUEST_DELAY", seconds, default = 3)]
    pub request_delay: ExactDuration,

    #[env("PIHPS_TIMEOUT", seconds, default = 60)]
    pub timeout: ExactDuration,

    /// The market types to import, as PIHPS `price_type_id`s such as `1,3`.
    #[env("PIHPS_MARKET_TYPES", default = MarketTypes(vec![MarketType::Traditional]))]
    pub market_types: MarketTypes,

    /// The largest day-over-day change accepted as real, as a fraction (0.5 is 50%).
    #[env("PIHPS_MAX_DAILY_CHANGE", default = 0.5)]
    pub max_daily_change: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MarketTypes(pub Vec<MarketType>);

impl FromStr for MarketTypes {
    type Err = UnknownMarketType;

    fn from_str(list: &str) -> Result<Self, Self::Err> {
        list.split(',')
            .filter(|item| !item.trim().is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

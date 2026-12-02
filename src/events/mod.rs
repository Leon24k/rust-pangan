use laravel::event::Event;
use laravel::queue::Queueable;
use laravel::time::civil::Date;

use crate::models::MarketType;

/// The daily import stored a region's prices for a date it had none for.
#[derive(Debug, Event, Queueable)]
pub struct PricesImported {
    pub region_id: i64,
    pub market_type: MarketType,
    pub date: Date,
}

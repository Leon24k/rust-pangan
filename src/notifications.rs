use laravel::notification;
use laravel::notification::{Mail, Selected};
use laravel::time::civil::Date;

use crate::mail::PriceAlertEmail;
use crate::models::{Commodity, Direction, MarketType, Region, User};
use crate::support::prices::Change;

/// The rules of one user's that fired in one region's market on one date.
#[derive(Clone, Debug)]
pub struct PriceAlert {
    pub region: Region,
    pub market_type: MarketType,
    pub date: Date,
    pub moves: Vec<PriceMove>,
}

/// One fired rule: the commodity's price moved past the rule's threshold over its window.
#[derive(Clone, Debug)]
pub struct PriceMove {
    pub commodity: Commodity,
    pub direction: Direction,
    pub window_days: i16,
    pub change: Change,
}

#[notification]
impl PriceAlert {
    fn mail(&self, user: &User) -> PriceAlertEmail {
        PriceAlertEmail {
            user: user.clone(),
            alert: self.clone(),
        }
    }

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        if user.receives_email_alerts() {
            channels.add(Mail);
        }
    }
}

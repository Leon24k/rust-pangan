use laravel::notification;
use laravel::notification::{Mail, Selected};
use laravel::time::civil::Date;

use crate::mail::{PriceAlertEmail, WeeklyDigestEmail};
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

/// One user's week: for each city they watch, what rose and fell most and how their own
/// commodities moved.
#[derive(Clone, Debug)]
pub struct WeeklyDigest {
    pub week_start: Date,
    pub cities: Vec<CityDigest>,
}

#[derive(Clone, Debug)]
pub struct CityDigest {
    pub region: Region,
    pub latest_date: Date,
    pub risers: Vec<CommodityChange>,
    pub fallers: Vec<CommodityChange>,
    pub watched: Vec<WatchedChange>,
}

#[derive(Clone, Debug)]
pub struct CommodityChange {
    pub commodity: Commodity,
    pub change: Change,
}

#[derive(Clone, Debug)]
pub struct WatchedChange {
    pub commodity: Commodity,
    pub latest_price: Option<i64>,
    pub change: Option<Change>,
}

#[notification]
impl WeeklyDigest {
    fn mail(&self, user: &User) -> WeeklyDigestEmail {
        WeeklyDigestEmail {
            user: user.clone(),
            digest: self.clone(),
        }
    }

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        if user.receives_email_digest() {
            channels.add(Mail);
        }
    }
}

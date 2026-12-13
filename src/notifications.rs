mod telegram;

use laravel::notification;
use laravel::notification::{Mail, Selected};
use laravel::time::civil::Date;

pub use self::telegram::{Telegram, TelegramMessage};
use crate::mail::{PriceAlertEmail, WeeklyDigestEmail};
use crate::models::{Commodity, Direction, MarketType, Region, User};
use crate::support::indonesian;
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

impl PriceMove {
    /// `naik 18% dalam 5 hari pasar, Rp63.500 -> Rp74.900`.
    pub fn summary(&self) -> String {
        let verb = match self.direction {
            Direction::Up => "naik",
            Direction::Down => "turun",
        };

        format!(
            "{verb} {} dalam {} hari pasar, {} -> {}",
            indonesian::percent(self.change.pct),
            self.window_days,
            indonesian::rupiah(self.change.from),
            indonesian::rupiah(self.change.to),
        )
    }
}

#[notification]
impl PriceAlert {
    fn mail(&self, user: &User) -> PriceAlertEmail {
        PriceAlertEmail {
            user: user.clone(),
            alert: self.clone(),
        }
    }

    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> laravel::Result<TelegramMessage> {
        telegram::price_alert(self)
    }

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        if user.receives_email_alerts() {
            channels.add(Mail);
        }
        if user.receives_telegram() {
            channels.add(Telegram);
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

impl WatchedChange {
    /// `naik 18%, Rp63.500 -> Rp74.900`, or why there's nothing to compare.
    pub fn summary(&self) -> String {
        match (self.change, self.latest_price) {
            (Some(change), _) => indonesian::movement(&change),
            (None, Some(price)) => format!("{} (belum cukup data untuk dibandingkan)", indonesian::rupiah(price)),
            (None, None) => "belum ada harga minggu ini".to_owned(),
        }
    }
}

#[notification]
impl WeeklyDigest {
    fn mail(&self, user: &User) -> WeeklyDigestEmail {
        WeeklyDigestEmail {
            user: user.clone(),
            digest: self.clone(),
        }
    }

    #[via(Telegram)]
    fn telegram(&self, _user: &User) -> laravel::Result<TelegramMessage> {
        telegram::weekly_digest(self)
    }

    fn channels(&self, user: &User, channels: &mut Selected<Self, User>) {
        if user.receives_email_digest() {
            channels.add(Mail);
        }
        if user.receives_telegram() {
            channels.add(Telegram);
        }
    }
}

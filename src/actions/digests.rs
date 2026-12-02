use std::collections::HashMap;
use std::collections::hash_map::Entry;

use laravel::db;
use laravel::notification;
use laravel::prelude::*;
use laravel::time::civil::Date;

use crate::config::telegram::TelegramBot;
use crate::models::{Commodity, MarketType, Price, User, WatchItem};
use crate::notifications::{CityDigest, CommodityChange, WatchedChange, WeeklyDigest};
use crate::support::pihps::{CommodityId, PIHPS_TIME_ZONE};
use crate::support::prices::{self, Change};

const TOP_RISERS: usize = 5;
const TOP_FALLERS: usize = 3;

/// One city's week, shared by every user who watches something there.
struct CityWeek {
    latest_date: Option<Date>,
    latest: HashMap<CommodityId, i64>,
    changes: HashMap<CommodityId, Change>,
    risers: Vec<CommodityChange>,
    fallers: Vec<CommodityChange>,
}

/// Queues this week's digest for every user who wants one by email or Telegram and watches
/// something, or only for `only_user`, and returns how many were queued. Each user gets at most
/// one per week (Monday to Sunday in Jakarta), however often this runs.
pub async fn send_weekly(only_user: Option<i64>) -> laravel::Result<usize> {
    let today = laravel::now().in_tz(PIHPS_TIME_ZONE)?.date();
    let week_start = today.minus(i64::from(today.weekday().to_monday_zero_offset()).days());

    let mut wants_digest = User::weekly_digest.eq(true) & User::email_verified_at.is_not_null();
    if laravel::config().section::<TelegramBot>().is_enabled() {
        wants_digest |= User::telegram_chat_id.is_not_null() & User::telegram_alerts.eq(true);
    }
    let mut users = User::query().filter(wants_digest);
    if let Some(id) = only_user {
        users = users.filter(User::id.eq(id));
    }
    let users = users.order_by(User::id.asc()).get().await?;
    let user_ids: Vec<i64> = users.iter().map(|user| user.id).collect();

    let mut items_by_user: HashMap<i64, Vec<WatchItem>> = HashMap::new();
    for item in WatchItem::query()
        .filter(WatchItem::user_id.is_in(&user_ids) & WatchItem::market_type.eq(MarketType::Traditional.code()))
        .with((WatchItem::region, WatchItem::commodity))
        .get()
        .await?
    {
        items_by_user.entry(item.user_id).or_default().push(item);
    }

    let commodities: HashMap<CommodityId, Commodity> = Commodity::all()
        .await?
        .into_iter()
        .map(|commodity| (commodity.id, commodity))
        .collect();
    let mut weeks: HashMap<i64, CityWeek> = HashMap::new();
    let mut queued = 0;

    for user in &users {
        let Some(items) = items_by_user.get_mut(&user.id) else {
            continue;
        };
        items.sort_by(|a, b| {
            (&a.region.name, a.region_id, a.commodity.sort).cmp(&(&b.region.name, b.region_id, b.commodity.sort))
        });

        for item in items.iter() {
            if let Entry::Vacant(entry) = weeks.entry(item.region_id) {
                entry.insert(city_week(item.region_id, &commodities).await?);
            }
        }

        let cities = digest_cities(items, &weeks);
        if cities.is_empty() || !claim(user, week_start).await? {
            continue;
        }

        notification::to(user)
            .queue(WeeklyDigest { week_start, cities })
            .await?;
        queued += 1;
    }

    Ok(queued)
}

async fn city_week(region_id: i64, commodities: &HashMap<CommodityId, Commodity>) -> laravel::Result<CityWeek> {
    let trading_days = i64::try_from(prices::WEEK)? + 1;
    let series = Price::recent_series(region_id, MarketType::Traditional, trading_days).await?;

    let latest_date = series
        .values()
        .flat_map(|series| series.points().last())
        .map(|point| point.date)
        .max();
    let latest = series
        .iter()
        .filter_map(|(&id, series)| Some((id, series.points().iter().rev().find_map(|point| point.price_rupiah)?)))
        .collect();
    let changes: HashMap<CommodityId, Change> = series
        .iter()
        .filter_map(|(&id, series)| Some((id, prices::change_over(series, prices::WEEK)?)))
        .collect();

    let mut ranked: Vec<CommodityChange> = changes
        .iter()
        .filter_map(|(id, &change)| {
            Some(CommodityChange {
                commodity: commodities.get(id)?.clone(),
                change,
            })
        })
        .collect();
    ranked.sort_by(|a, b| {
        b.change
            .pct
            .total_cmp(&a.change.pct)
            .then(a.commodity.sort.cmp(&b.commodity.sort))
    });

    let risers = ranked
        .iter()
        .filter(|ranked| ranked.change.pct > 0.0)
        .take(TOP_RISERS)
        .cloned()
        .collect();
    let fallers = ranked
        .iter()
        .rev()
        .filter(|ranked| ranked.change.pct < 0.0)
        .take(TOP_FALLERS)
        .cloned()
        .collect();

    Ok(CityWeek {
        latest_date,
        latest,
        changes,
        risers,
        fallers,
    })
}

/// The user's cities with data, in the order of their sorted watch items.
fn digest_cities(items: &[WatchItem], weeks: &HashMap<i64, CityWeek>) -> Vec<CityDigest> {
    let mut cities: Vec<CityDigest> = Vec::new();

    for item in items {
        let week = &weeks[&item.region_id];
        let Some(latest_date) = week.latest_date else {
            continue;
        };

        let watched = WatchedChange {
            commodity: (*item.commodity).clone(),
            latest_price: week.latest.get(&item.commodity_id).copied(),
            change: week.changes.get(&item.commodity_id).copied(),
        };

        match cities.last_mut() {
            Some(city) if city.region.id == item.region_id => city.watched.push(watched),
            _ => cities.push(CityDigest {
                region: (*item.region).clone(),
                latest_date,
                risers: week.risers.clone(),
                fallers: week.fallers.clone(),
                watched: vec![watched],
            }),
        }
    }

    cities
}

/// Records that the user gets this week's digest, or returns `false` when they already have.
async fn claim(user: &User, week_start: Date) -> laravel::Result<bool> {
    let (user_id, now) = (user.id, laravel::now().timestamp());

    let claimed = db::query!(
        "INSERT INTO digest_sends (user_id, week_start, created_at, updated_at)
         VALUES ({user_id}, {week_start}, {now}, {now})
         ON CONFLICT (user_id, week_start) DO NOTHING
         RETURNING id"
    )
    .insert_returning_id()
    .await?;

    Ok(claimed.is_some())
}

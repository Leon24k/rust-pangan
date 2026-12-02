use std::collections::{BTreeMap, HashSet};

use laravel::db;
use laravel::model::update;
use laravel::notification;
use laravel::numeric::Decimal;
use laravel::time::civil::Date;

use crate::models::{AlertRule, MarketType, Price, Region, RuleState, User, WatchItem};
use crate::notifications::{PriceAlert, PriceMove};
use crate::support::alerts::{self, Transition};
use crate::support::prices::{self, Change};

/// The longest window a rule can have, in trading days.
const LONGEST_WINDOW: i64 = 20;

#[derive(Debug, Default)]
pub struct Evaluation {
    pub fired: usize,
    pub rearmed: usize,
    pub notified_users: usize,
}

struct Fired<'a> {
    item: &'a WatchItem,
    rule: &'a AlertRule,
    change: Change,
}

/// Runs every alert rule watching one region's market against its prices up to `date`, records
/// each rule that fires, and queues one alert per user listing their fired rules. A date that was
/// already evaluated records and sends nothing again.
pub async fn evaluate(region_id: i64, market_type: MarketType, date: Date) -> laravel::Result<Evaluation> {
    let region = Region::find_or_fail(region_id).await?;
    let items = WatchItem::query()
        .filter(WatchItem::region_id.eq(region_id) & WatchItem::market_type.eq(market_type.code()))
        .with((WatchItem::commodity, WatchItem::alert_rules))
        .get()
        .await?;
    let series = Price::series_until(region_id, market_type, date, LONGEST_WINDOW + 1).await?;

    let mut fired = Vec::new();
    let mut rearmed = Vec::new();

    for item in &items {
        for rule in item.alert_rules.iter() {
            let change = series
                .get(&item.commodity_id)
                .zip(usize::try_from(rule.window_days).ok())
                .and_then(|(series, window)| prices::change_over(series, window));
            let threshold = rule.threshold_pct.to_f64().unwrap_or(f64::INFINITY);

            match (alerts::evaluate(rule.direction, threshold, rule.state, change), change) {
                (Transition::Fire, Some(change)) => fired.push(Fired { item, rule, change }),
                (Transition::Rearm, _) => rearmed.push(rule.id),
                _ => {}
            }
        }
    }

    db::transaction(async |_| {
        let recorded = record(&fired, date).await?;
        let fired_ids: Vec<i64> = fired.iter().map(|fired| fired.rule.id).collect();

        update!(AlertRule::query().filter(AlertRule::id.is_in(&fired_ids)) { state: RuleState::Triggered }).await?;
        update!(AlertRule::query().filter(AlertRule::id.is_in(&rearmed)) { state: RuleState::Armed }).await?;

        let fresh: Vec<&Fired> = fired.iter().filter(|fired| recorded.contains(&fired.rule.id)).collect();
        let notified_users = notify(&region, market_type, date, &fresh).await?;

        Ok(Evaluation {
            fired: fresh.len(),
            rearmed: rearmed.len(),
            notified_users,
        })
    })
    .await
}

/// Stores an alert event for each fired rule and returns the rules that had none yet for `date`.
async fn record(fired: &[Fired<'_>], date: Date) -> laravel::Result<HashSet<i64>> {
    struct Row {
        alert_rule_id: i64,
        from_price: i64,
        to_price: i64,
        pct: Decimal,
    }

    if fired.is_empty() {
        return Ok(HashSet::new());
    }

    let mut rows = Vec::with_capacity(fired.len());
    for fired in fired {
        rows.push(Row {
            alert_rule_id: fired.rule.id,
            from_price: fired.change.from,
            to_price: fired.change.to,
            pct: Decimal::try_from(fired.change.pct)?.round(2),
        });
    }
    let now = laravel::now().timestamp();

    let recorded = db::query!(
        "INSERT INTO alert_events (alert_rule_id, price_date, from_price, to_price, pct, created_at, updated_at)
         SELECT incoming.alert_rule_id, {date}, incoming.from_price, incoming.to_price, incoming.pct, {now}, {now}
         FROM (VALUES {...rows(alert_rule_id, from_price, to_price, pct)}) AS incoming (alert_rule_id, from_price, to_price, pct)
         ON CONFLICT (alert_rule_id, price_date) DO NOTHING
         RETURNING alert_rule_id"
    )
    .insert_returning_all_as::<i64>()
    .await?;

    Ok(recorded.into_iter().collect())
}

/// Queues one alert per user with every rule of theirs that fired, returning how many users.
async fn notify(region: &Region, market_type: MarketType, date: Date, fired: &[&Fired<'_>]) -> laravel::Result<usize> {
    let mut moves_by_user: BTreeMap<i64, Vec<PriceMove>> = BTreeMap::new();
    for fired in fired {
        moves_by_user.entry(fired.item.user_id).or_default().push(PriceMove {
            commodity: (*fired.item.commodity).clone(),
            direction: fired.rule.direction,
            window_days: fired.rule.window_days,
            change: fired.change,
        });
    }

    let user_ids: Vec<i64> = moves_by_user.keys().copied().collect();
    let users = User::query().filter(User::id.is_in(&user_ids)).get().await?;

    for user in &users {
        let Some(mut moves) = moves_by_user.remove(&user.id) else {
            continue;
        };
        moves.sort_by_key(|price_move| (price_move.commodity.sort, price_move.window_days));

        notification::to(user)
            .queue(PriceAlert {
                region: region.clone(),
                market_type,
                date,
                moves,
            })
            .await?;
    }

    Ok(users.len())
}

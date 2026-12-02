use laravel::model::{BelongsTo, create, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::WatchItem;

/// When to alert the owner of a watch item: once the price moves `threshold_pct` percent in
/// `direction` over `window_days` trading days. A triggered rule stays quiet until the move
/// falls back below half the threshold.
#[model]
pub struct AlertRule {
    pub id: i64,
    #[serde(skip)]
    pub watch_item_id: i64,
    pub direction: Direction,
    pub threshold_pct: Decimal,
    pub window_days: i16,
    #[default]
    pub state: RuleState,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,

    #[belongs_to]
    pub watch_item: BelongsTo<WatchItem>,
}

impl AlertRule {
    /// Every new watch item gets this rule, so alerts work before the user sets anything up.
    pub async fn create_default(watch_item: &WatchItem) -> laravel::Result<AlertRule> {
        create!(AlertRule {
            watch_item_id: watch_item.id,
            direction: Direction::Up,
            threshold_pct: Decimal::from(15),
            window_days: 5_i16,
        })
        .await
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RuleState {
    #[default]
    Armed,
    Triggered,
}

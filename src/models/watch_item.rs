use laravel::auth::{Access, policy};
use laravel::db::Condition;
use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use crate::models::{AlertRule, Commodity, MarketType, Region, User};

/// One region, commodity, and market a user keeps an eye on; a user's watchlist is all of theirs.
#[model]
pub struct WatchItem {
    pub id: i64,
    #[serde(skip)]
    pub user_id: i64,
    pub region_id: i64,
    pub commodity_id: i64,
    #[default]
    pub market_type: i16,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,

    #[belongs_to]
    pub region: BelongsTo<Region>,
    #[belongs_to]
    pub commodity: BelongsTo<Commodity>,
    #[has_many]
    pub alert_rules: HasMany<AlertRule>,
}

impl WatchItem {
    pub fn is_owned_by(user: &User) -> Condition {
        WatchItem::user_id.eq(user.id)
    }

    /// The user's items in one region's market, or none for a guest.
    pub async fn watched_in(
        user: Option<&User>,
        region_id: i64,
        market_type: MarketType,
    ) -> laravel::Result<Vec<WatchItem>> {
        let Some(user) = user else {
            return Ok(Vec::new());
        };

        WatchItem::query()
            .filter(
                WatchItem::is_owned_by(user)
                    & WatchItem::region_id.eq(region_id)
                    & WatchItem::market_type.eq(market_type.code()),
            )
            .get()
            .await
    }
}

pub struct WatchItemPolicy;

/// Another user's watch item answers as missing, so ids don't reveal whose items exist.
#[policy]
impl WatchItemPolicy {
    /// Changing the item's alert rules.
    pub fn update(user: &User, watch_item: &WatchItem) -> Access {
        Self::owner_only(user, watch_item)
    }

    pub fn delete(user: &User, watch_item: &WatchItem) -> Access {
        Self::owner_only(user, watch_item)
    }
}

impl WatchItemPolicy {
    fn owner_only(user: &User, watch_item: &WatchItem) -> Access {
        if watch_item.user_id == user.id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

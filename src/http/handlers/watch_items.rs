pub mod alert_rules;

use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::actions;
use crate::models::{AlertRule, Commodity, Region, User, WatchItem, WatchItemPolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct NewWatchItem {
    #[validate(required, exists(Region::id))]
    region_id: i64,
    #[validate(required, exists(Commodity::id))]
    commodity_id: i64,
}

/// The user's watched commodities with each one's latest price and weekly change.
#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let watch_items = actions::watchlist::priced(&user).await?;

    Ok(inertia::render("WatchItems/Index", props! { watch_items }))
}

/// Watches a commodity in a city with the default alert rule; watching it again changes nothing.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewWatchItem>,
) -> laravel::Result<Redirect> {
    let created = db::transaction(async |_| {
        let watch_item = create!(WatchItem {
            user_id: user.id,
            region_id: input.region_id,
            commodity_id: input.commodity_id,
        })
        .await?;

        AlertRule::create_default(&watch_item).await
    })
    .await;

    match created {
        Ok(_) => {}
        Err(error) if db::is_unique_violation(&error) => {}
        Err(error) => return Err(error),
    }

    Ok(Redirect::back())
}

pub async fn destroy(user: Authenticated<User>, watch_item: WatchItem) -> laravel::Result<Redirect> {
    user.authorize(WatchItemPolicy::delete, &watch_item).await?;

    watch_item.delete().await?;

    Ok(Redirect::back())
}

use laravel::model::{create, update};
use laravel::numeric::Decimal;
use laravel::prelude::*;

use crate::models::{AlertRule, Direction, RuleState, User, WatchItem, WatchItemPolicy};

#[laravel::input(fills = AlertRule)]
#[validate(authenticated)]
pub struct AlertRuleInput {
    #[validate(required.message("Pilih naik atau turun."))]
    direction: Direction,
    #[validate(
        required.message("Isi batas persentase."),
        min_value(1).message("Batas paling kecil :min%."),
        max_value(300).message("Batas paling besar :max%.")
    )]
    threshold_pct: Decimal,
    #[validate(
        required.message("Pilih jangka waktunya."),
        one_of("1", "5", "20").message("Pilih 1, 5, atau 20 hari pasar.")
    )]
    window_days: i16,
}

pub async fn store(
    user: Authenticated<User>,
    watch_item: WatchItem,
    Valid(input): Valid<AlertRuleInput>,
) -> laravel::Result<Redirect> {
    user.authorize(WatchItemPolicy::update, &watch_item).await?;

    create!(AlertRule {
        watch_item_id: watch_item.id,
        ..input
    })
    .await?;

    Ok(Redirect::back())
}

/// Changes a rule and arms it again, so the new threshold can alert right away.
pub async fn update(
    user: Authenticated<User>,
    watch_item: WatchItem,
    mut alert_rule: AlertRule,
    Valid(input): Valid<AlertRuleInput>,
) -> laravel::Result<Redirect> {
    authorize(&user, &watch_item, &alert_rule).await?;

    update!(alert_rule {
        state: RuleState::Armed,
        ..input
    })
    .await?;

    Ok(Redirect::back())
}

pub async fn destroy(
    user: Authenticated<User>,
    watch_item: WatchItem,
    alert_rule: AlertRule,
) -> laravel::Result<Redirect> {
    authorize(&user, &watch_item, &alert_rule).await?;

    alert_rule.delete().await?;

    Ok(Redirect::back())
}

/// A rule is the user's through its watch item; any other pairing answers as missing.
async fn authorize(user: &Authenticated<User>, watch_item: &WatchItem, alert_rule: &AlertRule) -> laravel::Result<()> {
    user.authorize(WatchItemPolicy::update, watch_item).await?;

    laravel::abort_unless(alert_rule.watch_item_id == watch_item.id, 404)
}

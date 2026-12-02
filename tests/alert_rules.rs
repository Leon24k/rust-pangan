mod common;

use app::models::{AlertRule, Direction, RuleState, User, WatchItem};
use laravel::model::update;
use laravel::testing::prelude::*;

use common::{commodity, jakarta_pusat, watch};

#[laravel::test]
async fn watching_a_commodity_adds_the_default_rule(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    jakarta_pusat().await?;
    commodity(16, "Cabai Rawit Merah").await?;

    app.post("/pantauan")
        .acting_as(&user)
        .form([("region_id", "34"), ("commodity_id", "16")])
        .await
        .assert_redirect();

    let watch_item = WatchItem::first_where(WatchItem::user_id.eq(user.id)).await?.unwrap();
    let rules = AlertRule::query()
        .filter(AlertRule::watch_item_id.eq(watch_item.id))
        .get()
        .await?;
    assert_eq!(rules.len(), 1);
    assert_eq!(
        (
            rules[0].direction,
            rules[0].threshold_pct.to_f64(),
            rules[0].window_days,
            rules[0].state
        ),
        (Direction::Up, Some(15.0), 5, RuleState::Armed)
    );

    app.get("/pantauan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("watch_items.0.alert_rules", 1)
        .equals("watch_items.0.alert_rules.0.direction", "up")
        .equals("watch_items.0.alert_rules.0.window_days", 5);

    app.delete(format!("/pantauan/{}", watch_item.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.assert_database_empty("alert_rules").await;

    Ok(())
}

#[laravel::test]
async fn a_user_adds_edits_and_deletes_a_rule(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    let (watch_item, mut default_rule) = watch(&user, &jakarta, &cabai).await?;
    let rules = format!("/pantauan/{}/aturan", watch_item.id);

    app.post(&rules)
        .acting_as(&user)
        .from("/pantauan")
        .form([("direction", "down"), ("threshold_pct", "10"), ("window_days", "20")])
        .await
        .assert_redirect_to("/pantauan");
    app.assert_database_has(
        "alert_rules",
        json!({ "watch_item_id": watch_item.id, "direction": "down", "window_days": 20, "state": "armed" }),
    )
    .await;

    update!(default_rule {
        state: RuleState::Triggered
    })
    .await?;
    app.put(format!("{rules}/{}", default_rule.id))
        .acting_as(&user)
        .from("/pantauan")
        .form([("direction", "up"), ("threshold_pct", "7.5"), ("window_days", "1")])
        .await
        .assert_redirect_to("/pantauan");
    let edited = AlertRule::find_or_fail(default_rule.id).await?;
    assert_eq!(
        (edited.threshold_pct.to_f64(), edited.window_days, edited.state),
        (Some(7.5), 1, RuleState::Armed)
    );

    app.delete(format!("{rules}/{}", default_rule.id))
        .acting_as(&user)
        .await
        .assert_redirect();
    app.assert_model_missing(&default_rule).await;
    app.assert_database_count("alert_rules", 1).await;

    Ok(())
}

#[laravel::test]
async fn rules_need_a_threshold_from_1_to_300_and_a_known_window(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    let (watch_item, _) = watch(&user, &jakarta, &cabai).await?;
    let rules = format!("/pantauan/{}/aturan", watch_item.id);

    for (threshold, window, invalid) in [
        ("0", "5", "threshold_pct"),
        ("301", "5", "threshold_pct"),
        ("15", "7", "window_days"),
    ] {
        app.post(&rules)
            .acting_as(&user)
            .form([
                ("direction", "up"),
                ("threshold_pct", threshold),
                ("window_days", window),
            ])
            .await
            .assert_invalid(&[invalid]);
    }
    app.post(&rules)
        .acting_as(&user)
        .form([("direction", "sideways"), ("threshold_pct", "15"), ("window_days", "5")])
        .await
        .assert_invalid(&["direction"]);
    app.assert_database_count("alert_rules", 1).await;

    Ok(())
}

#[laravel::test]
async fn another_users_rules_are_not_found(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    let bawang = commodity(10, "Bawang Merah Ukuran Sedang").await?;
    let (watch_item, rule) = watch(&owner, &jakarta, &cabai).await?;
    let (strangers_item, _) = watch(&stranger, &jakarta, &bawang).await?;
    let rule_form = [("direction", "down"), ("threshold_pct", "10"), ("window_days", "20")];

    app.post(format!("/pantauan/{}/aturan", watch_item.id))
        .acting_as(&stranger)
        .form(rule_form)
        .await
        .assert_not_found();
    app.put(format!("/pantauan/{}/aturan/{}", watch_item.id, rule.id))
        .acting_as(&stranger)
        .form(rule_form)
        .await
        .assert_not_found();
    app.delete(format!("/pantauan/{}/aturan/{}", watch_item.id, rule.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.delete(format!("/pantauan/{}/aturan/{}", strangers_item.id, rule.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.assert_model_exists(&rule).await;
    assert_eq!(AlertRule::find_or_fail(rule.id).await?.direction, Direction::Up);
    app.assert_database_count("alert_rules", 2).await;

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) {
    app.post("/pantauan/1/aturan")
        .form([("direction", "up"), ("threshold_pct", "15"), ("window_days", "5")])
        .await
        .assert_redirect_to("/login");
}

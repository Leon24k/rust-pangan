use app::http::handlers::unsubscribes::{self, EmailList};
use app::models::User;
use laravel::testing::prelude::*;
use laravel::url;

fn path(url: &str) -> &str {
    &url[url.find("/berhenti-langganan").unwrap()..]
}

#[laravel::test]
async fn a_user_turns_alert_and_digest_emails_off_and_on(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/pengaturan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Settings/Edit")
        .equals("email_alerts", true)
        .equals("weekly_digest", true);

    app.put("/pengaturan")
        .acting_as(&user)
        .from("/pengaturan")
        .json(json!({ "email_alerts": false, "weekly_digest": true }))
        .await
        .assert_redirect_to("/pengaturan");
    let user = User::find_or_fail(user.id).await?;
    assert!(!user.email_alerts && user.weekly_digest);

    app.put("/pengaturan")
        .acting_as(&user)
        .json(json!({ "email_alerts": true, "weekly_digest": false }))
        .await
        .assert_redirect();
    let user = User::find_or_fail(user.id).await?;
    assert!(user.email_alerts && !user.weekly_digest);

    app.put("/pengaturan")
        .acting_as(&user)
        .json(json!({ "email_alerts": true }))
        .await
        .assert_invalid(&["weekly_digest"]);

    Ok(())
}

#[laravel::test]
async fn guests_are_sent_to_login(app: Application) {
    app.get("/pengaturan").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn opening_the_signed_link_only_asks_so_link_scanners_unsubscribe_no_one(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let link = url::signed_route(unsubscribes::create, (user.id, EmailList::Alerts))?;

    app.get(path(&link))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Unsubscribes/Create")
        .equals("list", "peringatan")
        .satisfies("action", |action: String| action.ends_with(path(&link)));

    let user = User::find_or_fail(user.id).await?;
    assert!(user.email_alerts && user.weekly_digest);

    Ok(())
}

#[laravel::test]
async fn posting_to_the_signed_link_turns_alert_emails_off_without_logging_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let link = url::signed_route(unsubscribes::create, (user.id, EmailList::Alerts))?;

    app.post(path(&link))
        .form([("List-Unsubscribe", "One-Click")])
        .await
        .assert_ok()
        .assert_inertia()
        .component("Unsubscribes/Show")
        .equals("list", "peringatan");

    let user = User::find_or_fail(user.id).await?;
    assert!(!user.email_alerts && user.weekly_digest);

    Ok(())
}

#[laravel::test]
async fn posting_to_the_signed_link_in_a_digest_turns_only_the_digest_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let link = url::signed_route(unsubscribes::create, (user.id, EmailList::Digest))?;

    app.post(path(&link))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("list", "ringkasan");

    let user = User::find_or_fail(user.id).await?;
    assert!(user.email_alerts && !user.weekly_digest);

    Ok(())
}

#[laravel::test]
async fn a_tampered_unsubscribe_link_is_rejected(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let victim = User::factory().create().await?;
    let link = url::signed_route(unsubscribes::create, (user.id, EmailList::Alerts))?;
    let tampered = path(&link).replacen(
        &format!("/berhenti-langganan/{}/", user.id),
        &format!("/berhenti-langganan/{}/", victim.id),
        1,
    );

    app.get(&tampered).await.assert_forbidden();
    app.post(&tampered).await.assert_forbidden();
    app.post(format!("/berhenti-langganan/{}/peringatan", user.id))
        .await
        .assert_forbidden();
    app.post(path(&link).replacen("/peringatan", "/ringkasan", 1))
        .await
        .assert_forbidden();

    assert!(User::find_or_fail(victim.id).await?.email_alerts);
    let user = User::find_or_fail(user.id).await?;
    assert!(user.email_alerts && user.weekly_digest);

    Ok(())
}

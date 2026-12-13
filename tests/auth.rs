use app::mail::{ResetPasswordLink, VerifyEmailAddress};
use app::models::User;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_user_registers_verifies_their_email_logs_out_and_back_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    let registered = app
        .post("/register")
        .form([
            ("name", "Siti Aminah"),
            ("email", "Siti@Example.com"),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await;
    registered.assert_redirect_to("/verify-email").assert_authenticated();

    let user = User::first_where(User::email.eq("siti@example.com")).await?.unwrap();
    assert_eq!(user.email_verified_at, None);

    app.get("/pantauan")
        .acting_as(&user)
        .await
        .assert_redirect_to("/verify-email");

    let emails = mail.queued::<VerifyEmailAddress>();
    assert_eq!(emails.len(), 1);
    assert_eq!(emails[0].subject(), "Verifikasi alamat email Anda");
    assert!(emails[0].has_to("siti@example.com"));
    app.get(&emails[0].mailable().url)
        .acting_as(&user)
        .await
        .assert_redirect_to("/pantauan");

    let user = User::find_or_fail(user.id).await?;
    assert!(user.email_verified_at.is_some());

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/")
        .assert_guest();

    app.post("/login")
        .form([("email", "siti@example.com"), ("password", "password123")])
        .await
        .assert_redirect_to("/pantauan")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn an_email_can_only_register_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/register")
        .form([
            ("name", "Siti Aminah"),
            ("email", user.email.as_str()),
            ("password", "password123"),
            ("password_confirmation", "password123"),
        ])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_does_not_log_in(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_invalid_messages(&[("email", "Email atau kata sandi salah.")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_attempts_are_throttled_after_five_failures(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_invalid(&["email"]);
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_guest_returns_to_the_page_they_logged_in_from(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: "password" }).await?;

    let login_page = app.get("/login?kembali=/regions/34/commodities/16").await;
    login_page.assert_ok();

    app.post("/login")
        .with_cookies_from(&login_page)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/regions/34/commodities/16");

    let elsewhere = app.get("/login?kembali=//evil.example").await;
    app.post("/login")
        .with_cookies_from(&elsewhere)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/pantauan");

    Ok(())
}

#[laravel::test]
async fn users_can_reset_their_password(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_redirect();

    let emails = mail.queued::<ResetPasswordLink>();
    assert_eq!(emails[0].subject(), "Atur ulang kata sandi Anda");
    let link = &emails[0].mailable().url;
    let token = link
        .split_once("/reset-password/")
        .and_then(|(_, rest)| rest.split('?').next())
        .unwrap()
        .to_owned();

    app.get(link)
        .await
        .assert_ok()
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("email", user.email.as_str());

    app.post("/reset-password")
        .form([
            ("token", token.as_str()),
            ("email", user.email.as_str()),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "new-password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_stale_reset_link_asks_for_a_new_one(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get(format!("/reset-password/not-a-token?email={}", user.email))
        .await
        .assert_redirect_to("/forgot-password")
        .assert_session_has(
            "status",
            "Tautan atur ulang itu sudah kedaluwarsa atau tidak valid. Minta tautan baru.",
        );

    app.post("/reset-password")
        .form([
            ("token", "not-a-token"),
            ("email", user.email.as_str()),
            ("password", "new-password"),
            ("password_confirmation", "new-password"),
        ])
        .await
        .assert_invalid_messages(&[(
            "email",
            "Tautan atur ulang itu sudah kedaluwarsa atau tidak valid. Minta tautan baru.",
        )]);

    Ok(())
}

#[laravel::test]
async fn reset_link_requests_are_throttled(app: Application) -> laravel::Result<()> {
    for _ in 0..3 {
        app.post("/forgot-password")
            .form([("email", "siapa@example.com")])
            .await
            .assert_redirect();
    }

    app.post("/forgot-password")
        .form([("email", "siapa@example.com")])
        .await
        .assert_status(429);

    Ok(())
}

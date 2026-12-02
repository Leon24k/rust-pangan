mod common;

use std::time::Duration;

use app::actions;
use app::events::PricesImported;
use app::jobs::SendWeeklyDigests;
use app::mail::{PriceAlertEmail, WeeklyDigestEmail};
use app::models::{MarketType, TelegramLinkToken, User};
use laravel::http::client::{self, HttpFake, Request};
use laravel::mail;
use laravel::model::update;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use serde_json::Value;

use common::{commodity, jakarta_pusat, record, watch};

const SECRET: &str = "webhook-secret";
const CHAT: i64 = 555_001;

fn telegram_app() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123456:test-token")
        .with_env("TELEGRAM_BOT_USERNAME", "HargaPanganBot")
        .with_env("TELEGRAM_WEBHOOK_SECRET", SECRET)
        .create()
}

fn no_telegram_app() -> Application {
    app::testing::configure().with_env("TELEGRAM_BOT_TOKEN", "").create()
}

fn telegram_ok() -> HttpFake {
    client::fake().with(
        "api.telegram.org/*",
        json!({ "ok": true, "result": { "message_id": 1 } }),
    )
}

fn update(chat_id: i64, text: &str) -> Value {
    json!({
        "update_id": 1001,
        "message": {
            "message_id": 7,
            "chat": { "id": chat_id, "type": "private" },
            "text": text,
        },
    })
}

async fn send(app: &Application, chat_id: i64, text: &str) -> TestResponse {
    app.post("/telegram/webhook")
        .header("x-telegram-bot-api-secret-token", SECRET)
        .json(update(chat_id, text))
        .await
}

/// Every message the bot sent, as (chat id, text).
fn sent_messages(http: &HttpFake) -> Vec<(i64, String)> {
    http.sent()
        .iter()
        .filter(|request: &&Request| request.url().ends_with("/sendMessage"))
        .map(|request| {
            let data = request.data();
            (
                data["chat_id"].as_i64().unwrap(),
                data["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn imported() -> PricesImported {
    PricesImported {
        region_id: 34,
        market_type: MarketType::Traditional,
        date: date(2026, 12, 1),
    }
}

#[laravel::test(app = telegram_app)]
async fn a_start_link_connects_the_chat_to_the_account(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = TelegramLinkToken::issue(&user).await?;
    let http = telegram_ok();

    send(&app, CHAT, &format!("/start {code}")).await.assert_ok();

    assert_eq!(User::find_or_fail(user.id).await?.telegram_chat_id, Some(CHAT));
    let [(chat_id, text)] = sent_messages(&http).try_into().unwrap();
    assert_eq!(chat_id, CHAT);
    let masked = format!("{}***@{}", &user.email[..1], user.email.split_once('@').unwrap().1);
    assert!(
        text.contains(&format!("Terhubung dengan akun <b>{masked}</b>")),
        "{text}"
    );
    http.assert_sent(|request| request.data()["parse_mode"] == "HTML");

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn an_expired_start_link_links_nothing(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = TelegramLinkToken::issue(&user).await?;
    let http = telegram_ok();
    app.travel(16.minutes());

    send(&app, CHAT, &format!("/start {code}")).await.assert_ok();

    assert_eq!(User::find_or_fail(user.id).await?.telegram_chat_id, None);
    let [(_, text)] = sent_messages(&http).try_into().unwrap();
    assert!(text.contains("Tautan ini tidak berlaku lagi"), "{text}");
    assert!(text.contains("/pengaturan"), "{text}");

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn a_used_start_link_cannot_link_another_chat(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = TelegramLinkToken::issue(&user).await?;
    let http = telegram_ok();

    send(&app, CHAT, &format!("/start {code}")).await.assert_ok();
    send(&app, 777_002, &format!("/start {code}")).await.assert_ok();

    assert_eq!(User::find_or_fail(user.id).await?.telegram_chat_id, Some(CHAT));
    let messages = sent_messages(&http);
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[1].0, 777_002);
    assert!(
        messages[1].1.contains("Tautan ini tidak berlaku lagi"),
        "{}",
        messages[1].1
    );

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn the_webhook_needs_telegrams_secret(app: Application) {
    let http = telegram_ok();

    app.post("/telegram/webhook")
        .json(update(CHAT, "/start"))
        .await
        .assert_unauthorized();
    app.post("/telegram/webhook")
        .header("x-telegram-bot-api-secret-token", "wrong-secret")
        .json(update(CHAT, "/start"))
        .await
        .assert_unauthorized();
    http.assert_nothing_sent();

    send(&app, CHAT, "/start").await.assert_ok();

    let [(_, text)] = sent_messages(&http).try_into().unwrap();
    assert!(text.contains("Hubungkan Telegram"), "{text}");
}

#[laravel::test(app = no_telegram_app)]
async fn without_a_bot_token_the_webhook_and_settings_stay_off(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let http = client::fake();

    send(&app, CHAT, "/start").await.assert_not_found();
    app.get("/pengaturan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("telegram", Value::Null);
    app.post("/pengaturan/telegram")
        .acting_as(&user)
        .await
        .assert_not_found();
    app.command("telegram:poll")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("TELEGRAM_BOT_TOKEN");
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn the_poller_answers_updates_and_asks_only_for_newer_ones(app: Application) {
    let http = client::fake()
        .with(
            "api.telegram.org/*/getUpdates",
            client::sequence()
                .push(json!({ "ok": true, "result": [update(CHAT, "/start")] }))
                .push(client::response().status(409).json(json!({
                    "ok": false,
                    "error_code": 409,
                    "description": "Conflict: can't use getUpdates method while webhook is active",
                }))),
        )
        .with(
            "api.telegram.org/*/sendMessage",
            json!({ "ok": true, "result": { "message_id": 1 } }),
        );

    app.command("telegram:poll")
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("telegram:webhook --delete");

    let [(chat_id, text)] = sent_messages(&http).try_into().unwrap();
    assert_eq!(chat_id, CHAT);
    assert!(text.contains("/pantauan"), "{text}");
    let polls: Vec<Value> = http
        .sent()
        .iter()
        .filter(|request| request.url().ends_with("/getUpdates"))
        .map(Request::data)
        .collect();
    assert!(polls[0].get("offset").is_none(), "{:?}", polls[0]);
    assert_eq!(polls[1]["offset"], 1002);
}

#[laravel::test(app = telegram_app)]
async fn stop_unlinks_the_chat(app: Application) -> laravel::Result<()> {
    let user = User::factory().with_telegram(CHAT).create().await?;
    let http = telegram_ok();

    send(&app, CHAT, "/stop").await.assert_ok();
    send(&app, CHAT, "/stop").await.assert_ok();

    assert_eq!(User::find_or_fail(user.id).await?.telegram_chat_id, None);
    let messages = sent_messages(&http);
    assert!(messages[0].1.contains("Chat ini sudah diputus"), "{}", messages[0].1);
    assert!(messages[1].1.contains("belum terhubung"), "{}", messages[1].1);

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn pantauan_replies_with_the_watched_prices(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    let beras = commodity(1, "Beras Kualitas Bawah I").await?;
    let bawang = commodity(10, "Bawang Merah Ukuran Sedang").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    record(&jakarta, &beras, [15_050, 15_050, 15_050, 15_050, 15_050, 15_050]).await?;
    let user = User::factory().with_telegram(CHAT).create().await?;
    for watched in [&cabai, &beras, &bawang] {
        watch(&user, &jakarta, watched).await?;
    }
    let http = telegram_ok();

    send(&app, CHAT, "/pantauan").await.assert_ok();

    let [(_, text)] = sent_messages(&http).try_into().unwrap();
    assert!(
        text.contains(
            "<b>Kota Jakarta Pusat</b>\n\
             • <b>Beras Kualitas Bawah I</b>: Rp15.050/kg (1 Desember 2026), seminggu tetap Rp15.050\n\
             • <b>Bawang Merah Ukuran Sedang</b>: belum ada harga\n\
             • <b>Cabai Rawit Merah</b>: Rp74.900/kg (1 Desember 2026), seminggu naik 18%, Rp63.500 -&gt; Rp74.900"
        ),
        "{text}"
    );
    assert!(text.contains("/pantauan\">Pantauan</a>"), "{text}");

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn a_fired_rule_reaches_email_and_the_linked_chat(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let linked = User::factory().with_telegram(CHAT).create().await?;
    let unlinked = User::factory().create().await?;
    watch(&linked, &jakarta, &cabai).await?;
    watch(&unlinked, &jakarta, &cabai).await?;
    let mail = mail::fake();
    let http = telegram_ok();

    imported().dispatch().await?;

    mail.assert_queued_where::<PriceAlertEmail>(|email| email.has_to(&linked.email));
    mail.assert_queued_where::<PriceAlertEmail>(|email| email.has_to(&unlinked.email));
    let [(chat_id, text)] = sent_messages(&http).try_into().unwrap();
    assert_eq!(chat_id, CHAT);
    assert!(
        text.starts_with("<b>Harga bergerak di Kota Jakarta Pusat</b>"),
        "{text}"
    );
    assert!(
        text.contains("• <b>Cabai Rawit Merah</b> naik 18% dalam 5 hari bursa, Rp63.500 -&gt; Rp74.900"),
        "{text}"
    );
    assert!(text.contains("/regions/34/commodities/16\">Lihat grafik</a>"), "{text}");
    app.assert_database_count("alert_events", 2).await;

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn telegram_alerts_follow_their_own_switch_not_the_email_one(_app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let mut chat_only = User::factory().with_telegram(CHAT).create().await?;
    update!(chat_only { email_alerts: false }).await?;
    let mut email_only = User::factory().with_telegram(777_002).create().await?;
    update!(email_only { telegram_alerts: false }).await?;
    watch(&chat_only, &jakarta, &cabai).await?;
    watch(&email_only, &jakarta, &cabai).await?;
    let mail = mail::fake();
    let http = telegram_ok();

    imported().dispatch().await?;

    assert_eq!(mail.queued::<PriceAlertEmail>().len(), 1);
    mail.assert_queued_where::<PriceAlertEmail>(|email| email.has_to(&email_only.email));
    let [(chat_id, _)] = sent_messages(&http).try_into().unwrap();
    assert_eq!(chat_id, CHAT);

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn names_are_escaped_for_telegrams_html(_app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let odd = commodity(16, "Cabai <Rawit> & \"Merah\"").await?;
    record(&jakarta, &odd, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let user = User::factory().with_telegram(CHAT).create().await?;
    watch(&user, &jakarta, &odd).await?;
    let _mail = mail::fake();
    let http = telegram_ok();

    imported().dispatch().await?;

    let [(_, text)] = sent_messages(&http).try_into().unwrap();
    assert!(
        text.contains("<b>Cabai &lt;Rawit&gt; &amp; &quot;Merah&quot;</b> naik 18%"),
        "{text}"
    );
    assert!(!text.contains("<Rawit>"), "{text}");

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn a_chat_that_blocked_the_bot_is_unlinked(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let user = User::factory().with_telegram(CHAT).create().await?;
    watch(&user, &jakarta, &cabai).await?;
    let mail = mail::fake();
    let http = client::fake().with(
        "api.telegram.org/*",
        client::response().status(403).json(json!({
            "ok": false,
            "error_code": 403,
            "description": "Forbidden: bot was blocked by the user",
        })),
    );

    imported().dispatch().await?;

    http.assert_sent_count(1);
    assert_eq!(User::find_or_fail(user.id).await?.telegram_chat_id, None);
    mail.assert_queued_where::<PriceAlertEmail>(|email| email.has_to(&user.email));
    app.assert_database_count("alert_events", 1).await;

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn a_rate_limit_waits_as_long_as_telegram_asks(_app: Application) {
    let _http = client::fake().with(
        "api.telegram.org/*",
        client::response().status(429).json(json!({
            "ok": false,
            "error_code": 429,
            "description": "Too Many Requests: retry after 7",
            "parameters": { "retry_after": 7 },
        })),
    );

    let error = actions::telegram::deliver(CHAT, "Halo").await.unwrap_err();

    let wait: Duration = error.downcast_ref::<TooManyAttempts>().unwrap().retry_after().into();
    assert!(
        wait > Duration::from_secs(6) && wait <= Duration::from_secs(7),
        "{wait:?}"
    );
    assert!(!error.to_string().contains("test-token"));
}

#[laravel::test(app = telegram_app)]
async fn the_digest_goes_to_a_linked_chat_even_with_the_email_digest_off(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let mut user = User::factory().with_telegram(CHAT).create().await?;
    update!(user { weekly_digest: false }).await?;
    watch(&user, &jakarta, &cabai).await?;
    let mail = mail::fake();
    let http = telegram_ok();
    app.travel_to("2026-12-05T00:00:00Z".parse::<laravel::time::Timestamp>().unwrap());

    app.job(SendWeeklyDigests).await.assert_succeeded();

    assert!(mail.queued::<WeeklyDigestEmail>().is_empty());
    let [(chat_id, text)] = sent_messages(&http).try_into().unwrap();
    assert_eq!(chat_id, CHAT);
    assert!(text.starts_with("<b>Ringkasan harga pangan minggu ini</b>"), "{text}");
    assert!(
        text.contains("1. <b>Cabai Rawit Merah</b> naik 18%, Rp63.500 -&gt; Rp74.900"),
        "{text}"
    );
    assert!(
        text.contains("/?region=34\">Semua harga di Kota Jakarta Pusat</a>"),
        "{text}"
    );

    Ok(())
}

#[laravel::test(app = telegram_app)]
async fn settings_link_toggle_and_unlink_telegram(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/pengaturan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("telegram", json!({ "linked": false, "alerts": true }));

    app.post("/pengaturan/telegram")
        .acting_as(&user)
        .from("/pengaturan")
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Settings/Edit")
        .has_flash("telegram_link");
    let token = TelegramLinkToken::query()
        .filter(TelegramLinkToken::user_id.eq(user.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(token.token_hash.len(), 64);

    let mut user = User::find_or_fail(user.id).await?;
    update!(user { telegram_chat_id: CHAT }).await?;
    app.put("/pengaturan/telegram")
        .acting_as(&user)
        .json(json!({ "telegram_alerts": false }))
        .await
        .assert_redirect();
    assert!(!User::find_or_fail(user.id).await?.telegram_alerts);

    app.delete("/pengaturan/telegram")
        .acting_as(&user)
        .await
        .assert_redirect();
    assert_eq!(User::find_or_fail(user.id).await?.telegram_chat_id, None);

    Ok(())
}

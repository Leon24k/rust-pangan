mod common;

use app::events::PricesImported;
use app::mail::PriceAlertEmail;
use app::models::{AlertRule, Direction, MarketType, RuleState, User};
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::civil::date;

use common::{commodity, jakarta_pusat, record, watch};

fn imported() -> PricesImported {
    PricesImported {
        region_id: 34,
        market_type: MarketType::Traditional,
        date: date(2026, 12, 1),
    }
}

#[laravel::test]
async fn one_email_per_user_lists_every_rule_that_fired(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    let bawang = commodity(10, "Bawang Merah Ukuran Sedang").await?;
    let beras = commodity(1, "Beras Kualitas Bawah I").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    record(&jakarta, &bawang, [40_000, 40_000, 41_000, 44_000, 46_000, 48_000]).await?;
    record(&jakarta, &beras, [15_050, 15_050, 15_050, 15_050, 15_050, 15_100]).await?;
    let siti = User::factory().create().await?;
    let budi = User::factory().create().await?;
    for watched in [&cabai, &bawang, &beras] {
        watch(&siti, &jakarta, watched).await?;
    }
    watch(&budi, &jakarta, &cabai).await?;
    let mail = mail::fake();

    imported().dispatch().await?;

    assert_eq!(mail.queued::<PriceAlertEmail>().len(), 2);
    mail.assert_queued_where::<PriceAlertEmail>(|email| {
        email.has_to(&siti.email)
            && email.subject() == "Harga bergerak di Kota Jakarta Pusat"
            && email.text().is_some_and(|text| {
                text.contains("Cabai Rawit Merah naik 18% dalam 5 hari pasar, Rp63.500 -> Rp74.900")
                    && text.contains("Bawang Merah Ukuran Sedang naik 20% dalam 5 hari pasar, Rp40.000 -> Rp48.000")
                    && text.contains("/regions/34/commodities/16")
                    && text.contains("/pantauan")
                    && text.contains("/berhenti-langganan/")
                    && !text.contains("Beras")
            })
            && email
                .headers()
                .iter()
                .any(|(name, value)| name == "List-Unsubscribe-Post" && value == "List-Unsubscribe=One-Click")
    });
    mail.assert_queued_where::<PriceAlertEmail>(|email| {
        email.has_to(&budi.email) && email.mailable().alert.moves.len() == 1
    });
    app.assert_database_count("alert_events", 3).await;
    assert_eq!(
        AlertRule::query()
            .filter(AlertRule::state.eq(RuleState::Triggered))
            .count()
            .await?,
        3
    );

    Ok(())
}

#[laravel::test]
async fn evaluating_the_same_date_twice_sends_once(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let siti = User::factory().create().await?;
    let (_, mut rule) = watch(&siti, &jakarta, &cabai).await?;
    let mail = mail::fake();

    imported().dispatch().await?;
    update!(rule {
        state: RuleState::Armed
    })
    .await?;
    imported().dispatch().await?;

    assert_eq!(mail.queued::<PriceAlertEmail>().len(), 1);
    app.assert_database_count("alert_events", 1).await;
    app.assert_database_has(
        "alert_events",
        json!({ "alert_rule_id": rule.id, "price_date": "2026-12-01", "from_price": 63_500, "to_price": 74_900 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_triggered_rule_stays_quiet_until_the_move_fades(_app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let siti = User::factory().create().await?;
    let (_, rule) = watch(&siti, &jakarta, &cabai).await?;
    let mail = mail::fake();

    imported().dispatch().await?;
    let still_high = PricesImported {
        date: date(2026, 12, 2),
        ..imported()
    };
    still_high.dispatch().await?;

    assert_eq!(mail.queued::<PriceAlertEmail>().len(), 1);
    assert_eq!(AlertRule::find_or_fail(rule.id).await?.state, RuleState::Triggered);

    Ok(())
}

#[laravel::test]
async fn unverified_and_opted_out_users_get_no_email(app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [63_500, 64_000, 64_000, 65_000, 66_000, 74_900]).await?;
    let unverified = User::factory().unverified().create().await?;
    let mut opted_out = User::factory().create().await?;
    update!(opted_out { email_alerts: false }).await?;
    watch(&unverified, &jakarta, &cabai).await?;
    watch(&opted_out, &jakarta, &cabai).await?;
    let mail = mail::fake();

    imported().dispatch().await?;

    mail.assert_nothing_sent();
    app.assert_database_count("alert_events", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_falling_price_fires_a_down_rule(_app: Application) -> laravel::Result<()> {
    let jakarta = jakarta_pusat().await?;
    let cabai = commodity(16, "Cabai Rawit Merah").await?;
    record(&jakarta, &cabai, [80_000, 78_000, 75_000, 74_000, 72_000, 70_000]).await?;
    let siti = User::factory().create().await?;
    let (watch_item, _) = watch(&siti, &jakarta, &cabai).await?;
    create!(AlertRule {
        watch_item_id: watch_item.id,
        direction: Direction::Down,
        threshold_pct: "10".parse::<laravel::numeric::Decimal>()?,
        window_days: 5_i16,
    })
    .await?;
    let mail = mail::fake();

    imported().dispatch().await?;

    mail.assert_queued_where::<PriceAlertEmail>(|email| {
        email.text().is_some_and(|text| {
            text.contains("Cabai Rawit Merah turun 12,5% dalam 5 hari pasar, Rp80.000 -> Rp70.000")
                && !text.contains("naik")
        })
    });

    Ok(())
}

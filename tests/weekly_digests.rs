mod common;

use app::jobs::SendWeeklyDigests;
use app::mail::WeeklyDigestEmail;
use app::models::{Region, User};
use laravel::mail;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

use common::{commodity, jakarta_pusat, record, watch};

fn saturday_morning_in_jakarta() -> Timestamp {
    "2026-12-05T00:00:00Z".parse().unwrap()
}

/// A week in Jakarta Pusat where six commodities rose, two fell, and rice stayed put.
async fn seeded_week() -> laravel::Result<Region> {
    let jakarta = jakarta_pusat().await?;
    let week = [
        (
            1,
            "Beras Kualitas Bawah I",
            [15_050, 15_050, 15_050, 15_050, 15_050, 15_050],
        ),
        (7, "Jagung Pipilan", [7_000, 7_000, 7_000, 7_000, 7_050, 7_100]),
        (
            9,
            "Daging Sapi Kualitas 1",
            [130_000, 132_000, 135_000, 138_000, 140_000, 140_000],
        ),
        (
            10,
            "Bawang Merah Ukuran Sedang",
            [40_000, 40_000, 41_000, 44_000, 46_000, 48_000],
        ),
        (
            12,
            "Bawang Putih Ukuran Sedang",
            [38_000, 38_000, 38_500, 39_000, 39_000, 39_000],
        ),
        (
            16,
            "Cabai Rawit Merah",
            [63_500, 64_000, 64_000, 65_000, 66_000, 74_900],
        ),
        (
            20,
            "Telur Ayam Ras Segar",
            [30_000, 29_500, 29_000, 28_000, 27_500, 27_000],
        ),
        (21, "Gula Pasir Lokal", [18_000, 18_000, 17_800, 17_500, 17_000, 17_000]),
        (
            22,
            "Minyak Goreng Curah",
            [20_000, 20_000, 20_500, 20_500, 21_000, 21_000],
        ),
    ];

    for (id, name, prices) in week {
        let commodity = commodity(id, name).await?;
        record(&jakarta, &commodity, prices).await?;
    }

    Ok(jakarta)
}

async fn watcher(jakarta: &Region) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    for id in [16, 1] {
        watch(&user, jakarta, &app::models::Commodity::find_or_fail(id).await?).await?;
    }

    Ok(user)
}

#[laravel::test]
async fn the_digest_lists_a_citys_biggest_moves_and_the_users_own_commodities(app: Application) -> laravel::Result<()> {
    let jakarta = seeded_week().await?;
    let siti = watcher(&jakarta).await?;
    let mail = mail::fake();
    app.travel_to(saturday_morning_in_jakarta());

    app.job(SendWeeklyDigests).await.assert_succeeded();

    let digests = mail.queued::<WeeklyDigestEmail>();
    assert_eq!(digests.len(), 1);
    let digest = &digests[0];
    let text = digest.text().unwrap();
    assert!(digest.has_to(&siti.email));
    assert_eq!(digest.subject(), "Ringkasan harga pangan minggu ini");
    assert!(
        text.contains("== Kota Jakarta Pusat (data sampai 1 Desember 2026) =="),
        "{text}"
    );
    assert!(
        text.contains(
            "Yang makin mahal minggu ini:\n\
             1. Bawang Merah Ukuran Sedang naik 20%, Rp40.000 -> Rp48.000\n\
             2. Cabai Rawit Merah naik 18%, Rp63.500 -> Rp74.900\n\
             3. Daging Sapi Kualitas 1 naik 7,7%, Rp130.000 -> Rp140.000\n\
             4. Minyak Goreng Curah naik 5%, Rp20.000 -> Rp21.000\n\
             5. Bawang Putih Ukuran Sedang naik 2,6%, Rp38.000 -> Rp39.000\n\n"
        ),
        "{text}"
    );
    assert!(!text.contains("Jagung"), "{text}");
    assert!(
        text.contains(
            "Yang lebih murah:\n\
             1. Telur Ayam Ras Segar turun 10%, Rp30.000 -> Rp27.000\n\
             2. Gula Pasir Lokal turun 5,6%, Rp18.000 -> Rp17.000\n\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "Bahan yang Anda pantau:\n\
             - Beras Kualitas Bawah I tetap Rp15.050\n\
             - Cabai Rawit Merah naik 18%, Rp63.500 -> Rp74.900\n"
        ),
        "{text}"
    );
    assert!(text.contains("/?region=34"), "{text}");
    assert!(text.contains("Sumber: PIHPS Nasional, Bank Indonesia"), "{text}");
    assert!(text.contains("/berhenti-langganan/"), "{text}");
    assert!(
        digest
            .headers()
            .iter()
            .any(|(name, value)| name == "List-Unsubscribe-Post" && value == "List-Unsubscribe=One-Click")
    );
    app.assert_database_has(
        "digest_sends",
        json!({ "user_id": siti.id, "week_start": "2026-11-30" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_week_gets_one_digest_however_often_it_runs(app: Application) -> laravel::Result<()> {
    let jakarta = seeded_week().await?;
    watcher(&jakarta).await?;
    let mail = mail::fake();
    app.travel_to(saturday_morning_in_jakarta());

    app.job(SendWeeklyDigests).await.assert_succeeded();
    app.job(SendWeeklyDigests).await.assert_succeeded();
    assert_eq!(mail.queued::<WeeklyDigestEmail>().len(), 1);
    app.assert_database_count("digest_sends", 1).await;

    app.travel(7.days());
    app.job(SendWeeklyDigests).await.assert_succeeded();
    assert_eq!(mail.queued::<WeeklyDigestEmail>().len(), 2);
    app.assert_database_count("digest_sends", 2).await;

    Ok(())
}

#[laravel::test]
async fn only_verified_users_who_want_it_and_watch_something_get_a_digest(app: Application) -> laravel::Result<()> {
    let jakarta = seeded_week().await?;
    let cabai = app::models::Commodity::find_or_fail(16).await?;
    let unverified = User::factory().unverified().create().await?;
    let mut opted_out = User::factory().create().await?;
    update!(opted_out { weekly_digest: false }).await?;
    User::factory().create().await?;
    watch(&unverified, &jakarta, &cabai).await?;
    watch(&opted_out, &jakarta, &cabai).await?;
    let mail = mail::fake();
    app.travel_to(saturday_morning_in_jakarta());

    app.job(SendWeeklyDigests).await.assert_succeeded();

    mail.assert_nothing_sent();
    app.assert_database_empty("digest_sends").await;

    Ok(())
}

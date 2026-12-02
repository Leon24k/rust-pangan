use app::actions::prices;
use app::events::PricesImported;
use app::jobs::ImportDailyPrices;
use app::mail::PriceImportReport;
use app::models::{Commodity, MarketType, Price, PriceSnapshot, Region, SnapshotStatus};
use laravel::event;
use laravel::http::client;
use laravel::mail;
use laravel::model::{create, row};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::date;

const GRID: &str = include_str!("fixtures/pihps/grid_jakarta_pusat.json");
const COMMODITIES: &str = include_str!("fixtures/pihps/commodities.json");

fn with_admin() -> Application {
    app::testing::configure()
        .with_env("ADMIN_EMAIL", "ops@example.com")
        .create()
}

async fn jakarta_pusat() -> laravel::Result<Region> {
    let response: serde_json::Value = serde_json::from_str(COMMODITIES)?;
    let commodities = response["data"].as_array().unwrap().iter().filter_map(|item| {
        let id: i64 = item["id"].as_str()?.strip_prefix("com_")?.parse().ok()?;

        Some(row!(Commodity {
            id,
            category_name: "Fixture",
            name: item["name"].as_str()?.trim(),
            unit: "kg",
            sort: id as i32,
        }))
    });
    Commodity::insert(commodities).await?;

    create!(Region {
        id: 34,
        province_id: 13,
        province_name: "DKI Jakarta",
        name: "Kota Jakarta Pusat",
    })
    .await
}

fn wednesday_evening_in_jakarta() -> Timestamp {
    "2026-12-01T12:00:00Z".parse().unwrap()
}

#[laravel::test]
async fn importing_a_grid_twice_leaves_the_same_prices(_app: Application) -> laravel::Result<()> {
    let region = jakarta_pusat().await?;
    let http = client::fake().with("*GetGridDataDaerah*", GRID);
    let (start, end) = (date(2026, 11, 23), date(2026, 12, 2));

    let first = prices::import(&region, MarketType::Traditional, start, end)
        .await?
        .snapshot;
    let second = prices::import(&region, MarketType::Traditional, start, end)
        .await?
        .snapshot;

    assert_eq!((first.status, first.rows_imported), (SnapshotStatus::Imported, 147));
    assert_eq!((second.status, second.rows_imported), (SnapshotStatus::Imported, 147));
    assert_eq!(Price::query().count().await?, 147);
    http.assert_sent_count(2);

    let beras = Price::query()
        .filter(Price::commodity_id.eq(1) & Price::date.eq(date(2026, 11, 23)))
        .first()
        .await?
        .unwrap();
    assert_eq!((beras.price_rupiah, beras.snapshot_id), (15_050, second.id));

    Ok(())
}

#[laravel::test]
async fn the_daily_import_skips_regions_that_already_have_todays_prices(app: Application) -> laravel::Result<()> {
    jakarta_pusat().await?;
    let http = client::fake().with("*GetGridDataDaerah*", GRID);
    let mail = mail::fake();
    app.travel_to(wednesday_evening_in_jakarta());

    app.job(ImportDailyPrices).await.assert_succeeded();
    app.job(ImportDailyPrices).await.assert_succeeded();

    http.assert_sent_count(1);
    assert_eq!(Price::query().count().await?, 147);
    assert_eq!(PriceSnapshot::query().count().await?, 1);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_daily_import_announces_a_regions_new_prices(app: Application) -> laravel::Result<()> {
    jakarta_pusat().await?;
    let _http = client::fake().with("*GetGridDataDaerah*", GRID);
    let events = event::fake().only::<PricesImported>();
    app.travel_to(wednesday_evening_in_jakarta());

    app.job(ImportDailyPrices).await.assert_succeeded();

    events.assert_dispatched_times::<PricesImported>(1);
    events.assert_dispatched_where::<PricesImported>(|imported| {
        imported.region_id == 34
            && imported.market_type == MarketType::Traditional
            && imported.date == date(2026, 12, 1)
    });

    Ok(())
}

#[laravel::test(app = with_admin)]
async fn failed_imports_are_recorded_and_emailed(app: Application) -> laravel::Result<()> {
    jakarta_pusat().await?;
    let _http = client::fake().with("*GetGridDataDaerah*", client::response().status(503).body("down"));
    let mail = mail::fake();
    app.travel_to(wednesday_evening_in_jakarta());

    app.job(ImportDailyPrices).await.assert_failed();

    let snapshot = PriceSnapshot::query().first().await?.unwrap();
    assert_eq!((snapshot.status, snapshot.http_status), (SnapshotStatus::Failed, 503));
    assert_eq!(snapshot.error.as_deref(), Some("PIHPS answered with HTTP 503"));
    assert_eq!(snapshot.body, "down");
    assert_eq!(Price::query().count().await?, 0);
    mail.assert_sent_where::<PriceImportReport>(|sent| {
        sent.has_to("ops@example.com")
            && sent
                .text()
                .is_some_and(|text| text.contains("Kota Jakarta Pusat (#34)"))
    });

    Ok(())
}

#[laravel::test]
async fn a_failed_snapshot_imports_once_its_cause_is_fixed(_app: Application) -> laravel::Result<()> {
    let region = jakarta_pusat().await?;
    let _http = client::fake().with("*GetGridDataDaerah*", GRID.replace("Gula Pasir Lokal", "Gula Aren"));
    let (start, end) = (date(2026, 11, 23), date(2026, 12, 2));

    let error = prices::import(&region, MarketType::Traditional, start, end)
        .await
        .unwrap_err();
    let snapshot = PriceSnapshot::query().first().await?.unwrap();
    assert!(
        error
            .to_string()
            .contains("`Gula Aren` is not in the commodities table")
    );
    assert_eq!(snapshot.status, SnapshotStatus::Failed);
    assert_eq!(snapshot.error, Some(error.to_string()));

    let mut gula = Commodity::find_or_fail(21).await?;
    laravel::model::update!(gula { name: "Gula Aren" }).await?;
    let snapshot = prices::reparse(snapshot).await?.snapshot;

    assert_eq!(
        (snapshot.status, snapshot.rows_imported),
        (SnapshotStatus::Imported, 147)
    );
    assert_eq!(snapshot.error, None);
    assert_eq!(Price::query().count().await?, 147);

    Ok(())
}

#[laravel::test(app = with_admin)]
async fn a_typo_is_imported_as_a_suspect_price_and_reported(app: Application) -> laravel::Result<()> {
    jakarta_pusat().await?;
    let typo = GRID.replacen(r#""25/11/2026":"15,050""#, r#""25/11/2026":"1,505""#, 1);
    let _http = client::fake().with("*GetGridDataDaerah*", typo);
    let mail = mail::fake();
    app.travel_to(wednesday_evening_in_jakarta());

    app.job(ImportDailyPrices).await.assert_succeeded();

    let snapshot = PriceSnapshot::query().first().await?.unwrap();
    let suspects = Price::query().filter(Price::is_suspect.eq(true)).get().await?;
    assert_eq!(
        (snapshot.status, snapshot.rows_imported),
        (SnapshotStatus::Imported, 147)
    );
    assert_eq!(suspects.len(), 1);
    assert_eq!(
        (suspects[0].commodity_id, suspects[0].date, suspects[0].price_rupiah),
        (1, date(2026, 11, 25), 1_505)
    );
    mail.assert_sent_where::<PriceImportReport>(|sent| {
        sent.has_to("ops@example.com")
            && sent.text().is_some_and(|text| {
                text.contains(
                    "Kota Jakarta Pusat (#34) (Pasar Tradisional): Beras Kualitas Bawah I on 2026-11-25: Rp1505 after Rp15050",
                )
            })
    });

    Ok(())
}

#[laravel::test]
async fn replaying_an_older_snapshot_keeps_the_newer_prices(_app: Application) -> laravel::Result<()> {
    let region = jakarta_pusat().await?;
    let (start, end) = (date(2026, 11, 23), date(2026, 12, 2));
    let older = create!(PriceSnapshot {
        region_id: region.id,
        market_type: MarketType::Traditional.code(),
        start_date: start,
        end_date: end,
        http_status: 200,
        body: GRID.replace(r#""23/11/2026":"15,050""#, r#""23/11/2026":"14,900""#),
        status: SnapshotStatus::Failed,
        rows_imported: 0,
        fetched_at: laravel::now(),
    })
    .await?;
    let _http = client::fake().with("*GetGridDataDaerah*", GRID);
    let newer = prices::import(&region, MarketType::Traditional, start, end)
        .await?
        .snapshot;

    let replayed = prices::reparse(older).await?.snapshot;

    let beras = Price::query()
        .filter(Price::commodity_id.eq(1) & Price::date.eq(start))
        .first()
        .await?
        .unwrap();
    assert_eq!(replayed.status, SnapshotStatus::Imported);
    assert_eq!((beras.price_rupiah, beras.snapshot_id), (15_050, newer.id));
    assert_eq!(Price::query().count().await?, 147);

    Ok(())
}

async fn snapshot_of(region: &Region, body: String) -> laravel::Result<PriceSnapshot> {
    create!(PriceSnapshot {
        region_id: region.id,
        market_type: MarketType::Traditional.code(),
        start_date: date(2026, 11, 23),
        end_date: date(2026, 12, 2),
        http_status: 200,
        body,
        status: SnapshotStatus::Failed,
        rows_imported: 0,
        fetched_at: laravel::now(),
    })
    .await
}

async fn suspect_dates() -> laravel::Result<Vec<laravel::time::civil::Date>> {
    Price::query()
        .filter(Price::is_suspect.eq(true))
        .order_by(Price::date.asc())
        .pluck(Price::date)
        .await
}

#[laravel::test]
async fn replaying_a_snapshot_reports_no_new_suspects(_app: Application) -> laravel::Result<()> {
    let region = jakarta_pusat().await?;
    let typo = GRID.replacen(r#""25/11/2026":"15,050""#, r#""25/11/2026":"1,505""#, 1);
    let snapshot = snapshot_of(&region, typo).await?;

    let first = prices::reparse(snapshot.clone()).await?;
    let again = prices::reparse(snapshot).await?;

    assert_eq!(first.suspects.len(), 1);
    assert!(again.suspects.is_empty());
    assert_eq!(suspect_dates().await?, [date(2026, 11, 25)]);

    Ok(())
}

#[laravel::test]
async fn a_provisional_suspect_clears_once_the_next_day_keeps_the_level(_app: Application) -> laravel::Result<()> {
    let region = jakarta_pusat().await?;
    let jumped = GRID.replacen(r#""01/12/2026":"15,050""#, r#""01/12/2026":"45,150""#, 1);
    let confirmed = GRID.replacen(
        r#""01/12/2026":"15,050","02/12/2026":"-""#,
        r#""01/12/2026":"45,150","02/12/2026":"45,150""#,
        1,
    );
    let today = snapshot_of(&region, jumped).await?;
    let tomorrow = snapshot_of(&region, confirmed).await?;

    let provisional = prices::reparse(today).await?;
    assert_eq!(provisional.suspects.len(), 1);
    assert_eq!(suspect_dates().await?, [date(2026, 12, 1)]);

    let decided = prices::reparse(tomorrow).await?;
    assert!(decided.suspects.is_empty());
    assert_eq!(suspect_dates().await?, []);
    assert_eq!(decided.latest_new_date, Some(date(2026, 12, 2)));

    Ok(())
}

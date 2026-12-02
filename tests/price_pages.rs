use app::models::{Commodity, MarketType, Price, PriceSnapshot, Region, SnapshotStatus};
use laravel::model::{create, row, update};
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};

async fn region(id: i64, name: &str) -> laravel::Result<Region> {
    create!(Region {
        id,
        province_id: 13,
        province_name: "DKI Jakarta",
        name,
    })
    .await
}

async fn commodity(id: i64, category_name: &str, name: &str) -> laravel::Result<Commodity> {
    create!(Commodity {
        id,
        category_name,
        name,
        unit: "kg",
        sort: id as i32,
    })
    .await
}

async fn record(region: &Region, commodity: &Commodity, prices: &[(Date, i64)]) -> laravel::Result<()> {
    let snapshot = create!(PriceSnapshot {
        region_id: region.id,
        market_type: MarketType::Traditional.code(),
        start_date: prices[0].0,
        end_date: prices[prices.len() - 1].0,
        http_status: 200,
        body: "",
        status: SnapshotStatus::Imported,
        rows_imported: 0,
        fetched_at: laravel::now(),
    })
    .await?;

    Price::insert(prices.iter().map(|&(date, price_rupiah)| {
        row!(Price {
            region_id: region.id,
            commodity_id: commodity.id,
            market_type: MarketType::Traditional.code(),
            date,
            price_rupiah,
            snapshot_id: snapshot.id,
        })
    }))
    .await?;

    Ok(())
}

#[laravel::test]
async fn the_board_lists_every_commodity_with_its_weekly_change(app: Application) -> laravel::Result<()> {
    let jakarta = region(34, "Kota Jakarta Pusat").await?;
    let beras = commodity(1, "Beras", "Beras Kualitas Bawah I").await?;
    let cabai = commodity(13, "Cabai Merah", "Cabai Merah Besar").await?;
    commodity(16, "Cabai Rawit", "Cabai Rawit Merah").await?;
    let week = [
        date(2026, 11, 23),
        date(2026, 11, 24),
        date(2026, 11, 25),
        date(2026, 11, 26),
        date(2026, 11, 27),
        date(2026, 11, 30),
    ];
    record(&jakarta, &cabai, &week.map(|day| (day, 50_000))).await?;
    record(&jakarta, &cabai, &[(date(2026, 12, 1), 55_000)]).await?;
    record(&jakarta, &beras, &[(date(2026, 12, 1), 15_050)]).await?;

    let response = app.get("/").await;

    response.assert_cookie("region", "34");
    response
        .assert_inertia()
        .component("Prices/Index")
        .equals("region.name", "Kota Jakarta Pusat")
        .has_count("regions", 1)
        .equals("latest_date", "2026-12-01")
        .has_count("prices", 3)
        .equals("prices.0.commodity.name", "Beras Kualitas Bawah I")
        .equals(
            "prices.0.latest",
            json!({ "date": "2026-12-01", "price_rupiah": 15_050 }),
        )
        .equals("prices.0.weekly_change", json!(null))
        .equals("prices.1.latest.price_rupiah", 55_000)
        .equals(
            "prices.1.weekly_change",
            json!({ "from": 50_000, "to": 55_000, "pct": 10.0 }),
        )
        .equals("prices.2.latest", json!(null))
        .equals("prices.2.weekly_change", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_board_remembers_the_last_city_chosen(app: Application) -> laravel::Result<()> {
    region(34, "Kota Jakarta Pusat").await?;
    let bandung = region(25, "Kota Bandung").await?;

    app.get("/?region=25")
        .await
        .assert_cookie("region", "25")
        .assert_inertia()
        .equals("region.id", bandung.id);

    app.get("/")
        .cookie("region", "25")
        .await
        .assert_inertia()
        .equals("region.id", bandung.id);

    app.get("/?region=999")
        .cookie("region", "25")
        .await
        .assert_inertia()
        .equals("region.id", bandung.id);

    Ok(())
}

#[laravel::test]
async fn the_history_leaves_days_without_a_price_empty(app: Application) -> laravel::Result<()> {
    let jakarta = region(34, "Kota Jakarta Pusat").await?;
    let beras = commodity(1, "Beras", "Beras Kualitas Bawah I").await?;
    let cabai = commodity(16, "Cabai Rawit", "Cabai Rawit Merah").await?;
    let days = [
        date(2026, 11, 26),
        date(2026, 11, 27),
        date(2026, 11, 30),
        date(2026, 12, 1),
    ];
    record(&jakarta, &beras, &days.map(|day| (day, 15_050))).await?;
    record(
        &jakarta,
        &cabai,
        &[(days[0], 72_400), (days[1], 72_400), (days[3], 74_050)],
    )
    .await?;

    app.get("/regions/34/commodities/16")
        .await
        .assert_inertia()
        .component("Regions/Commodities/Show")
        .equals("region.name", "Kota Jakarta Pusat")
        .equals("commodity.name", "Cabai Rawit Merah")
        .equals(
            "points",
            json!([
                { "date": "2026-11-26", "price_rupiah": 72_400 },
                { "date": "2026-11-27", "price_rupiah": 72_400 },
                { "date": "2026-11-30", "price_rupiah": null },
                { "date": "2026-12-01", "price_rupiah": 74_050 },
            ]),
        )
        .equals("latest_date", "2026-12-01")
        .equals("weekly_change", json!(null))
        .equals("monthly_change", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_history_of_an_unknown_city_or_commodity_is_not_found(app: Application) -> laravel::Result<()> {
    region(34, "Kota Jakarta Pusat").await?;
    commodity(16, "Cabai Rawit", "Cabai Rawit Merah").await?;

    app.get("/regions/999/commodities/16").await.assert_status(404);
    app.get("/regions/34/commodities/999").await.assert_status(404);

    Ok(())
}

#[laravel::test]
async fn suspect_prices_are_shown_as_missing(app: Application) -> laravel::Result<()> {
    let jakarta = region(34, "Kota Jakarta Pusat").await?;
    let sapi = commodity(9, "Daging Sapi", "Daging Sapi Kualitas 1").await?;
    let days = [date(2026, 11, 24), date(2026, 11, 25), date(2026, 11, 26)];
    record(&jakarta, &sapi, &[(days[0], 170_000), (days[2], 170_000)]).await?;
    record(&jakarta, &sapi, &[(days[1], 17_000)]).await?;
    let mut typo = Price::query().filter(Price::date.eq(days[1])).first().await?.unwrap();
    update!(typo { is_suspect: true }).await?;

    app.get("/regions/34/commodities/9").await.assert_inertia().equals(
        "points",
        json!([
            { "date": "2026-11-24", "price_rupiah": 170_000 },
            { "date": "2026-11-26", "price_rupiah": 170_000 },
        ]),
    );

    Ok(())
}

use app::models::{Commodity, MarketType, Price, PriceSnapshot, Region, SnapshotStatus, User, WatchItem};
use laravel::model::{create, row};
use laravel::testing::prelude::*;
use laravel::time::civil::{Date, date};

async fn jakarta_pusat() -> laravel::Result<Region> {
    create!(Region {
        id: 34,
        province_id: 13,
        province_name: "DKI Jakarta",
        name: "Kota Jakarta Pusat",
    })
    .await
}

async fn cabai_rawit_merah() -> laravel::Result<Commodity> {
    create!(Commodity {
        id: 16,
        category_name: "Cabai Rawit",
        name: "Cabai Rawit Merah",
        unit: "kg",
        sort: 16,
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
async fn guests_are_sent_to_login(app: Application) {
    app.get("/pantauan").await.assert_redirect_to("/login");
    app.post("/pantauan")
        .form([("region_id", "34"), ("commodity_id", "16")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn a_user_watches_a_commodity_sees_its_price_and_stops_watching(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let jakarta = jakarta_pusat().await?;
    let cabai = cabai_rawit_merah().await?;
    let week = [
        date(2026, 11, 24),
        date(2026, 11, 25),
        date(2026, 11, 26),
        date(2026, 11, 27),
        date(2026, 11, 30),
    ];
    record(&jakarta, &cabai, &week.map(|day| (day, 60_000))).await?;
    record(&jakarta, &cabai, &[(date(2026, 12, 1), 66_000)]).await?;

    for _ in 0..2 {
        app.post("/pantauan")
            .acting_as(&user)
            .from("/?region=34")
            .form([("region_id", "34"), ("commodity_id", "16")])
            .await
            .assert_redirect_to("/?region=34");
    }
    app.assert_database_count("watch_items", 1).await;

    let watch_item = WatchItem::first_where(WatchItem::user_id.eq(user.id)).await?.unwrap();
    app.get("/pantauan")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("WatchItems/Index")
        .has_count("watch_items", 1)
        .equals("watch_items.0.id", watch_item.id)
        .equals("watch_items.0.region.name", "Kota Jakarta Pusat")
        .equals("watch_items.0.commodity.name", "Cabai Rawit Merah")
        .equals(
            "watch_items.0.latest",
            json!({ "date": "2026-12-01", "price_rupiah": 66_000 }),
        )
        .equals(
            "watch_items.0.weekly_change",
            json!({ "from": 60_000, "to": 66_000, "pct": 10.0 }),
        );

    app.get("/?region=34")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("watched", json!([watch_item]));
    app.get("/regions/34/commodities/16")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("watch_item.id", watch_item.id);

    app.delete(format!("/pantauan/{}", watch_item.id))
        .acting_as(&user)
        .from("/pantauan")
        .await
        .assert_redirect_to("/pantauan");
    app.assert_model_missing(&watch_item).await;

    Ok(())
}

#[laravel::test]
async fn guests_see_nothing_watched(app: Application) -> laravel::Result<()> {
    jakarta_pusat().await?;
    cabai_rawit_merah().await?;

    app.get("/").await.assert_inertia().equals("watched", json!([]));
    app.get("/regions/34/commodities/16")
        .await
        .assert_inertia()
        .equals("watch_item", json!(null));

    Ok(())
}

#[laravel::test]
async fn only_existing_cities_and_commodities_can_be_watched(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    jakarta_pusat().await?;

    app.post("/pantauan")
        .acting_as(&user)
        .form([("region_id", "34"), ("commodity_id", "999")])
        .await
        .assert_invalid(&["commodity_id"]);
    app.assert_database_empty("watch_items").await;

    Ok(())
}

#[laravel::test]
async fn another_users_watch_item_is_not_found(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    jakarta_pusat().await?;
    cabai_rawit_merah().await?;
    let watch_item = create!(WatchItem {
        user_id: owner.id,
        region_id: 34,
        commodity_id: 16,
    })
    .await?;

    app.delete(format!("/pantauan/{}", watch_item.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();
    app.assert_model_exists(&watch_item).await;

    app.get("/pantauan")
        .acting_as(&stranger)
        .await
        .assert_inertia()
        .has_count("watch_items", 0);

    Ok(())
}

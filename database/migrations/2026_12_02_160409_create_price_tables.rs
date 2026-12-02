use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("regions", |table| {
            table.big_integer("id").primary();
            table.integer("province_id").index();
            table.text("province_name");
            table.text("name");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("commodities", |table| {
            table.big_integer("id").primary();
            table.text("category_name");
            table.text("name").unique();
            table.text("unit");
            table.integer("sort");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("price_snapshots", |table| {
            table.id();
            table.foreign_id("region_id").constrained();
            table.small_integer("market_type");
            table.date("start_date");
            table.date("end_date");
            table.integer("http_status");
            table.text("body");
            table.text("status").index();
            table.text("error").nullable();
            table.integer("rows_imported");
            table.timestamp("fetched_at");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("prices", |table| {
            table.id();
            table.foreign_id("region_id").constrained();
            table.foreign_id("commodity_id").constrained();
            table.small_integer("market_type");
            table.date("date");
            table.big_integer("price_rupiah");
            table.foreign_id("snapshot_id").references("price_snapshots");
            table.timestamps();

            table.check("prices_price_rupiah_positive", col("price_rupiah").gt(0));
            table.unique(["region_id", "commodity_id", "market_type", "date"]);
            table.index(["commodity_id", "region_id", "market_type", "date"]);
        })
        .await
}

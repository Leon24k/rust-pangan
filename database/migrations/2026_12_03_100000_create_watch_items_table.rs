use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("watch_items", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("region_id").constrained();
            table.foreign_id("commodity_id").constrained();
            table.small_integer("market_type").default(1);
            table.timestamps();

            table.unique(["user_id", "region_id", "commodity_id", "market_type"]);
        })
        .await
}

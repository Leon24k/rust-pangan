use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.boolean("email_alerts").default(true);
        })
        .await?;

    tx.schema()
        .create("alert_rules", |table| {
            table.id();
            table.foreign_id("watch_item_id").constrained().cascade_on_delete();
            table.text("direction");
            table.decimal("threshold_pct", 6, 2);
            table.small_integer("window_days");
            table.text("state").default("armed");
            table.timestamps();

            table.check("alert_rules_threshold_pct_positive", col("threshold_pct").gt(0));
            table.index("watch_item_id");
        })
        .await?;

    tx.schema()
        .create("alert_events", |table| {
            table.id();
            table.foreign_id("alert_rule_id").constrained().cascade_on_delete();
            table.date("price_date");
            table.big_integer("from_price");
            table.big_integer("to_price");
            table.decimal("pct", 8, 2);
            table.timestamps();

            table.unique(["alert_rule_id", "price_date"]);
        })
        .await
}

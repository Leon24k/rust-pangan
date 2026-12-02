use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.boolean("weekly_digest").default(true);
        })
        .await?;

    // One row per user and week claims that week's digest, so a re-run never sends it twice...
    tx.schema()
        .create("digest_sends", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.date("week_start");
            table.timestamps();

            table.unique(["user_id", "week_start"]);
        })
        .await
}

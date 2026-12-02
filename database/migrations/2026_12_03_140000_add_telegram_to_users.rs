use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.big_integer("telegram_chat_id").nullable().unique();
            table.boolean("telegram_alerts").default(true);
        })
        .await?;

    // A one-time code in a t.me deep link proves which account a chat belongs to. Only its
    // SHA-256 is stored, so a database leak can't link someone else's chat...
    tx.schema()
        .create("telegram_link_tokens", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("token_hash").length(64).unique();
            table.timestamp("expires_at");
            table.timestamp("used_at").nullable();
            table.timestamps();
        })
        .await
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("prices", |table| {
            table.boolean("is_suspect").default(false);
        })
        .await?;

    // Everything shown to users reads this view, so a suspect price can't leak into a board, chart, or alert...
    tx.query("CREATE VIEW reported_prices AS SELECT * FROM prices WHERE NOT is_suspect")
        .statement()
        .await?;

    Ok(())
}

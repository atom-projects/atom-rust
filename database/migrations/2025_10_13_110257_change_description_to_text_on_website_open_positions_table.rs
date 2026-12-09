use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE website_open_positions MODIFY description TEXT NOT NULL")
        .statement()
        .await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE website_open_positions MODIFY description TEXT NOT NULL")
        .statement()
        .await?;

    Ok(())
}

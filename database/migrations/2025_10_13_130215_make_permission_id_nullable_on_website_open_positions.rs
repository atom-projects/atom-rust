use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE website_open_positions MODIFY permission_id INT(11) NULL")
        .statement()
        .await?;

    Ok(())
}

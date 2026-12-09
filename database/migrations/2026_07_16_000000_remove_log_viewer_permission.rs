use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("delete from `website_permissions` where `permission` = 'view_server_logs'")
        .statement()
        .await?;

    Ok(())
}

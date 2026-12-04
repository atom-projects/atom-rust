use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("delete from `website_permissions` where `permission` = 'view_server_logs'")
        .statement()
        .await?;

    Ok(())
}

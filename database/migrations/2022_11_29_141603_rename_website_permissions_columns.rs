use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_permissions` rename column `key` to `permission`").statement().await?;
    tx.query("alter table `website_permissions` rename column `value` to `min_rank`").statement().await?;
    tx.query("alter table `website_permissions` rename column `comment` to `description`").statement().await?;

    Ok(())
}

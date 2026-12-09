use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_permissions` rename column `key` to `permission`").statement().await?;
    tx.query("alter table `website_permissions` rename column `value` to `min_rank`").statement().await?;
    tx.query("alter table `website_permissions` rename column `comment` to `description`").statement().await?;

    Ok(())
}

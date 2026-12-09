use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_shop_articles` rename column `icon` to `icon_url`").statement().await?;

    Ok(())
}

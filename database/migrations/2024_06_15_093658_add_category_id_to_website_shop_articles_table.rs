use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_shop_articles` add `website_shop_category_id` bigint unsigned null after `id`").statement().await?;

    Ok(())
}

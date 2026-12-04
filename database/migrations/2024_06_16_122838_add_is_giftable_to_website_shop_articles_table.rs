use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_shop_articles` add `is_giftable` tinyint(1) not null default '1' after `position`").statement().await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_shop_categories` add `is_active` tinyint(1) not null default '1' after `icon`").statement().await?;
    tx.query("alter table `website_shop_categories` add `sort_order` int unsigned not null default '0' after `icon`").statement().await?;

    Ok(())
}

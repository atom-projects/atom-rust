use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_package_items` (`id` bigint unsigned not null auto_increment primary key, `website_shop_package_id` bigint unsigned not null, `website_shop_item_id` bigint unsigned not null, `quantity` int unsigned not null default '1', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_shop_package_items` add constraint `website_shop_package_items_website_shop_package_id_foreign` foreign key (`website_shop_package_id`) references `website_shop_packages` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_shop_package_items` add constraint `website_shop_package_items_website_shop_item_id_foreign` foreign key (`website_shop_item_id`) references `website_shop_items` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_shop_package_items` add unique `package_item_unique`(`website_shop_package_id`, `website_shop_item_id`)").statement().await?;

    Ok(())
}

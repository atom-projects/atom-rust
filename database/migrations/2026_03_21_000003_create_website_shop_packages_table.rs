use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_packages` (`id` bigint unsigned not null auto_increment primary key, `website_shop_category_id` bigint unsigned null, `sort_order` int unsigned not null default '0', `name` varchar(255) not null, `description` text null, `image` varchar(255) null, `price` int unsigned not null comment 'Price in cents', `min_rank` int unsigned null comment 'Minimum rank required to purchase', `max_rank` int unsigned null comment 'Maximum rank required to purchase', `limit_per_user` int unsigned null comment 'Max purchases per user', `stock` int unsigned null comment 'Total available stock', `is_giftable` tinyint(1) not null default '1', `available_from` timestamp null, `available_to` timestamp null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_shop_packages` add constraint `website_shop_packages_website_shop_category_id_foreign` foreign key (`website_shop_category_id`) references `website_shop_categories` (`id`) on delete set null").statement().await?;

    Ok(())
}

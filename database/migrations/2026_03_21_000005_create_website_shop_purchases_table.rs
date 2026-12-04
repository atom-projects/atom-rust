use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_purchases` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `website_shop_package_id` bigint unsigned not null, `gifted_to` int null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_shop_purchases` add constraint `website_shop_purchases_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_shop_purchases` add constraint `website_shop_purchases_website_shop_package_id_foreign` foreign key (`website_shop_package_id`) references `website_shop_packages` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_shop_purchases` add constraint `website_shop_purchases_gifted_to_foreign` foreign key (`gifted_to`) references `users` (`id`) on delete set null").statement().await?;
    tx.query("alter table `website_shop_purchases` add index `website_shop_purchases_user_id_website_shop_package_id_index`(`user_id`, `website_shop_package_id`)").statement().await?;

    Ok(())
}

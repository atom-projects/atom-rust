use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_used_shop_vouchers` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `voucher_id` bigint unsigned not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_used_shop_vouchers` add constraint `website_used_shop_vouchers_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_used_shop_vouchers` add constraint `website_used_shop_vouchers_voucher_id_foreign` foreign key (`voucher_id`) references `website_shop_vouchers` (`id`) on delete cascade").statement().await?;

    Ok(())
}

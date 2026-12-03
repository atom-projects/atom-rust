use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `user_referrals` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `referrals_total` bigint unsigned not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `user_referrals` add constraint `user_referrals_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `referrals` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `referred_user_id` bigint unsigned not null, `referred_user_ip` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `referrals` add constraint `referrals_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `referrals` add index `referrals_user_id_index`(`user_id`)").statement().await?;

    Ok(())
}

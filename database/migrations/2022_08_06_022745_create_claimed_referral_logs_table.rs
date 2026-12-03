use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `claimed_referral_logs` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `ip_address` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `claimed_referral_logs` add constraint `claimed_referral_logs_user_id_foreign` foreign key (`user_id`) references `users` (`id`)").statement().await?;
    tx.query("alter table `claimed_referral_logs` add index `claimed_referral_logs_user_id_index`(`user_id`)").statement().await?;

    Ok(())
}

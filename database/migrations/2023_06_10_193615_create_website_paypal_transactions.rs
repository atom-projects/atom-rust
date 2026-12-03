use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_paypal_transactions` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `transaction_id` varchar(255) not null, `status` varchar(255) null, `description` varchar(512) null, `amount` float(53) not null, `currency` varchar(255) not null default 'USD', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_paypal_transactions` add constraint `website_paypal_transactions_user_id_foreign` foreign key (`user_id`) references `users` (`id`)").statement().await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `users_session_logs` (`id` bigint unsigned not null auto_increment primary key, `user_id` int unsigned not null, `ip` varchar(100) not null default '0', `browser` text null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    Ok(())
}

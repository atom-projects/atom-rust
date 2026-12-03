use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_installation` (`id` bigint unsigned not null auto_increment primary key, `step` int unsigned null default '0', `completed` tinyint(1) not null default '0', `installation_key` varchar(255) null, `user_ip` varchar(255) null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    Ok(())
}

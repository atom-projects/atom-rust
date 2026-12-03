use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_open_positions` (`id` bigint unsigned not null auto_increment primary key, `permission_id` int not null, `description` varchar(255) not null, `apply_from` timestamp null, `apply_to` timestamp null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `tags` (`id` bigint unsigned not null auto_increment primary key, `name` varchar(255) not null, `background_color` varchar(10) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    Ok(())
}

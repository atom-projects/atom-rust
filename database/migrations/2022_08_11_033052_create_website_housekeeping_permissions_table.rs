use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_housekeeping_permissions` (`id` bigint unsigned not null auto_increment primary key, `permission` varchar(255) not null, `min_rank` int not null, `description` varchar(255) null comment 'Describes the permissions', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_housekeeping_permissions` add unique `website_housekeeping_permissions_permission_unique`(`permission`)").statement().await?;

    Ok(())
}

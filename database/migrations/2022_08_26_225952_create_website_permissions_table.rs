use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_permissions` (`id` bigint unsigned not null auto_increment primary key, `key` varchar(255) not null, `value` varchar(255) null, `comment` varchar(255) null comment 'Explanation on what the permission is used for', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_permissions` add unique `website_permissions_key_unique`(`key`)").statement().await?;

    Ok(())
}

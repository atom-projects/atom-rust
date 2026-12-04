use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_badges` (`id` bigint unsigned not null auto_increment primary key, `badge_key` varchar(255) not null, `badge_name` varchar(255) not null, `badge_description` text not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_badges` add unique `website_badges_badge_key_unique`(`badge_key`)").statement().await?;

    Ok(())
}

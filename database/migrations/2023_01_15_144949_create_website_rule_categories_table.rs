use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_rule_categories` (`id` bigint unsigned not null auto_increment primary key, `name` varchar(255) not null, `description` varchar(255) not null, `badge` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_rule_categories` add unique `website_rule_categories_name_unique`(`name`)").statement().await?;

    Ok(())
}

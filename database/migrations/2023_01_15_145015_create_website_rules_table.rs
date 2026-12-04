use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_rules` (`id` bigint unsigned not null auto_increment primary key, `category_id` bigint unsigned null, `paragraph` varchar(8) not null, `rule` text not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_rules` add constraint `website_rules_category_id_foreign` foreign key (`category_id`) references `website_rule_categories` (`id`) on delete set null").statement().await?;

    Ok(())
}

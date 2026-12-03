use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_rare_values` (`id` bigint unsigned not null auto_increment primary key, `category_id` bigint unsigned not null, `item_id` int null, `name` varchar(255) not null, `credit_value` varchar(255) null, `currency_value` varchar(255) null, `currency_type` varchar(255) not null default 'diamonds', `furniture_icon` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_rare_values` add constraint `website_rare_values_category_id_foreign` foreign key (`category_id`) references `website_rare_value_categories` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_rare_values` add index `website_rare_values_item_id_index`(`item_id`)").statement().await?;
    tx.query("alter table `website_rare_values` add index `website_rare_values_name_index`(`name`)").statement().await?;

    Ok(())
}

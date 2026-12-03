use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `home_items` (`id` bigint unsigned not null auto_increment primary key, `home_category_id` bigint unsigned null, `type` char(1) not null, `order` int not null default '0', `name` varchar(255) not null, `image` varchar(255) not null, `price` int not null, `currency_type` int not null default '-1', `enabled` tinyint(1) not null default '1', `limit` int null, `total_bought` int not null default '0', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `home_items` add constraint `home_items_home_category_id_foreign` foreign key (`home_category_id`) references `home_categories` (`id`) on delete set null").statement().await?;

    Ok(())
}

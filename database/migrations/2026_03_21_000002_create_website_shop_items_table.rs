use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_items` (`id` bigint unsigned not null auto_increment primary key, `name` varchar(255) not null, `image` varchar(255) null, `type` varchar(255) not null comment 'e.g. currency, furniture, badge, rank', `type_value` varchar(255) not null comment 'e.g. item id, currency type:amount (credits:100), badge code, rank id', `is_active` tinyint(1) not null default '1', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    Ok(())
}

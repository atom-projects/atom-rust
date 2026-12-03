use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_drawbadges` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `badge_path` varchar(255) not null, `badge_url` varchar(255) not null, `badge_name` varchar(255) not null, `badge_desc` varchar(255) not null, `published` tinyint(1) not null default '0', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_drawbadges` add constraint `website_drawbadges_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("insert into `website_settings` (`comment`, `key`, `value`) values ('Adjust here the amount that is required for buying a custom badge', 'drawbadge_currency_value', 150), ('Adjust here the currency type (credits, duckets, diamonds, points)', 'drawbadge_currency_type', 'credits')").statement().await?;

    Ok(())
}

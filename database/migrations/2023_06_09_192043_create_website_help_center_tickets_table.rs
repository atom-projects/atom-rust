use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_help_center_tickets` (`id` bigint unsigned not null auto_increment primary key, `user_id` int null, `category_id` bigint unsigned null, `title` varchar(255) not null, `content` text not null, `open` tinyint(1) not null default '1', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_help_center_tickets` add constraint `website_help_center_tickets_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_help_center_tickets` add constraint `website_help_center_tickets_category_id_foreign` foreign key (`category_id`) references `website_help_center_categories` (`id`) on delete cascade").statement().await?;

    Ok(())
}

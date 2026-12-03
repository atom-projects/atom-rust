use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_maintenance_tasks` (`id` bigint unsigned not null auto_increment primary key, `user_id` int null, `task` varchar(255) not null, `completed` tinyint(1) not null default '0', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_maintenance_tasks` add constraint `website_maintenance_tasks_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete set null").statement().await?;

    Ok(())
}

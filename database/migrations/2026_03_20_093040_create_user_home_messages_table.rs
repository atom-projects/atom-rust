use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `user_home_messages` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `recipient_user_id` int not null, `content` text not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `user_home_messages` add constraint `user_home_messages_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `user_home_messages` add constraint `user_home_messages_recipient_user_id_foreign` foreign key (`recipient_user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}

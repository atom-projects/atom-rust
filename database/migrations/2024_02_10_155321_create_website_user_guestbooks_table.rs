use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_user_guestbooks` (`id` bigint unsigned not null auto_increment primary key, `profile_id` int not null, `user_id` int not null, `message` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_user_guestbooks` add constraint `website_user_guestbooks_profile_id_foreign` foreign key (`profile_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_user_guestbooks` add constraint `website_user_guestbooks_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}

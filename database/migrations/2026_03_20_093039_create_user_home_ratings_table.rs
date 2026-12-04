use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `user_home_ratings` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `rated_user_id` int not null, `rating` int not null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `user_home_ratings` add constraint `user_home_ratings_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `user_home_ratings` add constraint `user_home_ratings_rated_user_id_foreign` foreign key (`rated_user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `user_home_ratings` add unique `user_home_ratings_user_id_rated_user_id_unique`(`user_id`, `rated_user_id`)").statement().await?;

    Ok(())
}

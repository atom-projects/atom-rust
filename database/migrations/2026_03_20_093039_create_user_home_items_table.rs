use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `user_home_items` (`id` bigint unsigned not null auto_increment primary key, `user_id` int not null, `home_item_id` bigint unsigned not null, `x` int not null default '0', `y` int not null default '0', `z` int not null default '0', `placed` tinyint(1) not null default '0', `is_reversed` tinyint(1) not null default '0', `extra_data` text null, `theme` varchar(15) null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `user_home_items` add constraint `user_home_items_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `user_home_items` add constraint `user_home_items_home_item_id_foreign` foreign key (`home_item_id`) references `home_items` (`id`) on delete cascade").statement().await?;

    Ok(())
}

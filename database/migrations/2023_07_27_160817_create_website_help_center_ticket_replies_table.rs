use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_help_center_ticket_replies` (`id` bigint unsigned not null auto_increment primary key, `ticket_id` bigint unsigned not null, `user_id` int not null, `content` text not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_help_center_ticket_replies` add constraint `website_help_center_ticket_replies_ticket_id_foreign` foreign key (`ticket_id`) references `website_help_center_tickets` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_help_center_ticket_replies` add constraint `website_help_center_ticket_replies_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}

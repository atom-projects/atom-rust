use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_article_comments` (`id` bigint unsigned not null auto_increment primary key, `article_id` bigint unsigned not null, `user_id` int not null, `comment` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_article_comments` add constraint `website_article_comments_article_id_foreign` foreign key (`article_id`) references `website_articles` (`id`) on delete cascade").statement().await?;
    tx.query("alter table `website_article_comments` add constraint `website_article_comments_user_id_foreign` foreign key (`user_id`) references `users` (`id`) on delete cascade").statement().await?;

    Ok(())
}

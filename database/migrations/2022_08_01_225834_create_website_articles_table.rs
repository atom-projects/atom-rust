use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_articles` (`id` bigint unsigned not null auto_increment primary key, `slug` varchar(255) not null, `title` varchar(255) not null, `short_story` varchar(255) not null, `full_story` longtext not null, `user_id` varchar(255) not null, `image` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_articles` add unique `website_articles_slug_unique`(`slug`)").statement().await?;

    Ok(())
}

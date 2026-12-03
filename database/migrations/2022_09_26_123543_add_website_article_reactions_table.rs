use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_article_reactions` (`id` bigint unsigned not null auto_increment primary key, `user_id` int unsigned not null, `article_id` bigint unsigned not null, `reaction` varchar(50) not null, `active` tinyint(1) not null default '1') default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_article_reactions` add constraint `website_article_reactions_article_id_foreign` foreign key (`article_id`) references `website_articles` (`id`) on delete cascade").statement().await?;

    Ok(())
}

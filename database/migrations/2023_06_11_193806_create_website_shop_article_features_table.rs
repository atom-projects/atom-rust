use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_article_features` (`id` bigint unsigned not null auto_increment primary key, `article_id` bigint unsigned not null, `features` json not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_shop_article_features` add constraint `website_shop_article_features_article_id_foreign` foreign key (`article_id`) references `website_shop_articles` (`id`) on delete cascade").statement().await?;

    Ok(())
}

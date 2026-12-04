use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_languages` (`id` bigint unsigned not null auto_increment primary key, `country_code` varchar(8) not null, `language` varchar(255) not null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_languages` add unique `website_languages_country_code_unique`(`country_code`)")
        .statement()
        .await?;
    tx.query("alter table `website_languages` add unique `website_languages_language_unique`(`language`)")
        .statement()
        .await?;

    Ok(())
}

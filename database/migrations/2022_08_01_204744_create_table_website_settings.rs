use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_settings` (`id` bigint unsigned not null auto_increment primary key, `key` varchar(255) not null, `value` varchar(255) not null, `comment` varchar(255) not null comment 'Add an explanation of the setting does') default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_settings` add unique `website_settings_key_unique`(`key`)").statement().await?;

    Ok(())
}

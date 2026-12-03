use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_help_center_categories` (`id` bigint unsigned not null auto_increment primary key, `name` varchar(255) not null, `content` text not null, `position` int unsigned not null default '1', `image_url` varchar(255) null, `button_text` varchar(255) null, `button_url` varchar(255) null, `button_color` varchar(16) not null default '#eeb425', `button_border_color` varchar(16) not null default '#facc15', `small_box` tinyint(1) not null default '0') default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_help_center_categories` add unique `website_help_center_categories_name_unique`(`name`)").statement().await?;

    Ok(())
}

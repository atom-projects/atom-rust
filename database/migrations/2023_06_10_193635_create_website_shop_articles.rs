use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_articles` (`id` bigint unsigned not null auto_increment primary key, `name` varchar(255) not null, `info` varchar(255) not null, `icon` varchar(255) not null, `color` varchar(255) not null, `costs` int unsigned not null, `give_rank` int null, `credits` int unsigned null, `duckets` int unsigned null, `diamonds` int unsigned null, `badges` varchar(255) null, `furniture` json null, `position` int unsigned not null default '0', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_shop_articles` add unique `website_shop_articles_name_unique`(`name`)")
        .statement()
        .await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_shop_vouchers` (`id` bigint unsigned not null auto_increment primary key, `code` varchar(255) not null, `max_uses` int unsigned not null default '1', `use_count` int unsigned not null default '0', `amount` int unsigned not null, `expires_at` timestamp null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_shop_vouchers` add unique `website_shop_vouchers_code_unique`(`code`)").statement().await?;

    Ok(())
}

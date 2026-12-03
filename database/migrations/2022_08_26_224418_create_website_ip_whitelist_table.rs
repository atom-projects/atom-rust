use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_ip_whitelist` (`id` bigint unsigned not null auto_increment primary key, `ip_address` varchar(255) not null, `asn` varchar(255) null, `whitelist_asn` tinyint(1) not null default '0', `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;

    Ok(())
}

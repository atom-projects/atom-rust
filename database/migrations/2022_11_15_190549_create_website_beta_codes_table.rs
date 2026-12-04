use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_beta_codes` (`id` bigint unsigned not null auto_increment primary key, `code` varchar(255) not null, `user_id` int null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_beta_codes` add unique `website_beta_codes_code_unique`(`code`)").statement().await?;

    Ok(())
}

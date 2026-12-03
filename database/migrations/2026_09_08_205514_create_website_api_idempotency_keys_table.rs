use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_api_idempotency_keys` (`id` bigint unsigned not null auto_increment primary key, `user_id` int unsigned not null, `operation` varchar(40) not null, `key_hash` varchar(64) not null, `request_hash` varchar(64) not null, `operation_reference` uuid not null, `response` json null, `expires_at` timestamp null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_api_idempotency_keys` add unique `website_api_idempotency_actor_operation_key`(`user_id`, `operation`, `key_hash`)").statement().await?;
    tx.query("alter table `website_api_idempotency_keys` add index `website_api_idempotency_keys_expires_at_index`(`expires_at`)").statement().await?;

    Ok(())
}

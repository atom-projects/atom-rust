use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `sessions` (`id` varchar(255) not null, `user_id` bigint unsigned null, `ip_address` varchar(45) null, `user_agent` text null, `payload` longtext not null, `last_activity` int not null, primary key (`id`)) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `sessions` add index `sessions_user_id_index`(`user_id`)").statement().await?;
    tx.query("alter table `sessions` add index `sessions_last_activity_index`(`last_activity`)").statement().await?;

    Ok(())
}

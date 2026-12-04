use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `taggables` (`tag_id` bigint unsigned not null, `taggable_type` varchar(255) not null, `taggable_id` bigint unsigned not null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `taggables` add index `taggables_taggable_type_taggable_id_index`(`taggable_type`, `taggable_id`)").statement().await?;

    Ok(())
}

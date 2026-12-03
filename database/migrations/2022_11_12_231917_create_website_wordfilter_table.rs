use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("create table `website_wordfilter` (`id` bigint unsigned not null auto_increment primary key, `word` varchar(255) not null, `created_at` timestamp null, `updated_at` timestamp null) default character set utf8mb4 collate 'utf8mb4_unicode_ci'").statement().await?;
    tx.query("alter table `website_wordfilter` add unique `website_wordfilter_word_unique`(`word`)").statement().await?;

    Ok(())
}

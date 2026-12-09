use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("website_articles", "deleted_at").await? {
        tx.query("alter table `website_articles` add `deleted_at` timestamp null after `updated_at`")
            .statement()
            .await?;
    }

    Ok(())
}

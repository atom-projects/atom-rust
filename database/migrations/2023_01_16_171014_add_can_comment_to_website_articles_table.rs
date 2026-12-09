use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("website_articles", "can_comment").await? {
        tx.query("alter table `website_articles` add `can_comment` tinyint(1) not null default '1' after `image`")
            .statement()
            .await?;
    }

    Ok(())
}

use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_settings` modify `value` text not null").statement().await?;

    Ok(())
}

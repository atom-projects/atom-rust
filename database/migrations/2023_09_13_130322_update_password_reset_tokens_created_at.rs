use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("password_reset_tokens").await? {
        return Ok(());
    }

    tx.query("alter table `password_reset_tokens` modify `created_at` timestamp not null default CURRENT_TIMESTAMP")
        .statement()
        .await?;

    Ok(())
}

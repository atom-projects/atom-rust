use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("drop table if exists `users_session_logs`").statement().await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("drop table if exists `users_session_logs`").statement().await?;

    Ok(())
}

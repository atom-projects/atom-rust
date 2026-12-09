use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `activity_log` modify `subject_id` varchar(255) not null").statement().await?;

    Ok(())
}

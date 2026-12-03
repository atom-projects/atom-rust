use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `activity_log` modify `subject_id` varchar(255) not null").statement().await?;

    Ok(())
}

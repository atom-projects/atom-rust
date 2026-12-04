use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("activity_log", "event").await? {
        tx.query("alter table `activity_log` add `event` varchar(255) null after `subject_type`")
            .statement()
            .await?;
    }

    Ok(())
}

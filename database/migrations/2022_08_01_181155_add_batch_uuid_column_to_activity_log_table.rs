use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_column("activity_log", "batch_uuid").await? {
        tx.query("alter table `activity_log` add `batch_uuid` uuid null after `properties`")
            .statement()
            .await?;
    }

    Ok(())
}

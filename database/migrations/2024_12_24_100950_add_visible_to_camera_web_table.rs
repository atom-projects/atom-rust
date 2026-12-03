use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("camera_web").await? || tx.schema().has_column("camera_web", "visible").await? {
        return Ok(());
    }

    tx.query("alter table `camera_web` add `visible` tinyint(1) not null default '1'")
        .statement()
        .await?;

    Ok(())
}

use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("update `website_paypal_transactions` set `description` = CONCAT('Legacy gateway status: ', status), `status` = 'REVIEW' where `status` is not null and `status` not in ('CREATED', 'LEGACY_CREATED', 'COMPLETED', 'CANCELLED', 'VOIDED', 'REVIEW')").statement().await?;

    Ok(())
}

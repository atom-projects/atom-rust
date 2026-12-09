use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("update `website_paypal_transactions` set `description` = CONCAT('Legacy gateway status: ', status), `status` = 'REVIEW' where `status` is not null and `status` not in ('CREATED', 'LEGACY_CREATED', 'COMPLETED', 'CANCELLED', 'VOIDED', 'REVIEW')").statement().await?;

    Ok(())
}

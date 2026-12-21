use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("insert ignore into `website_settings` (`key`, `value`, `comment`) values ('vote_site', 'findretros', 'The vote site players must vote on before they enter the hotel (findretros or habboretros)')").statement().await?;

    Ok(())
}

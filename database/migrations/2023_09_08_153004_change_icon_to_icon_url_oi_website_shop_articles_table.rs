use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("alter table `website_shop_articles` rename column `icon` to `icon_url`").statement().await?;

    Ok(())
}

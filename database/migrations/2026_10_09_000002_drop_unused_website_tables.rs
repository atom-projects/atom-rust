use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("drop table if exists `website_shop_article_features`").statement().await?;
    tx.query("drop table if exists `website_shop_articles`").statement().await?;
    tx.query("drop table if exists `website_user_guestbooks`").statement().await?;

    Ok(())
}

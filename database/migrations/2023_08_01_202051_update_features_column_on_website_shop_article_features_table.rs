use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("truncate table `website_shop_article_features`")
        .statement()
        .await?;
    tx.query("alter table `website_shop_article_features` rename column `features` to `content`")
        .statement()
        .await?;
    tx.query("alter table `website_shop_article_features` modify `content` varchar(255) not null")
        .statement()
        .await?;

    Ok(())
}

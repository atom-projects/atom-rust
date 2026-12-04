use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("insert into `website_settings` (`key`, `value`, `comment`) select 'seo_description', '', 'The meta description shown in search engine results and social media embeds (leave empty to use a default based on the hotel name)' from dual where not exists (select 1 from `website_settings` where `key` = 'seo_description')").statement().await?;
    tx.query("insert into `website_settings` (`key`, `value`, `comment`) select 'seo_keywords', '', 'Comma separated meta keywords for search engines (leave empty to use a default based on the hotel name)' from dual where not exists (select 1 from `website_settings` where `key` = 'seo_keywords')").statement().await?;

    Ok(())
}

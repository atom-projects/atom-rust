use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("insert into `website_settings` (`key`, `value`, `comment`) select 'flash_external_texts_file', '', 'The path to the flash client external_flash_texts file, used by the badge page (leave empty when not serving the flash client)' from dual where not exists (select 1 from `website_settings` where `key` = 'flash_external_texts_file')").statement().await?;

    Ok(())
}

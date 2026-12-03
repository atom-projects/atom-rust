use laravel::db::{self, AnyTransaction};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    let exists = db::query!(
        tx,
        "select exists(select * from `website_settings` where `key` = 'catalog_icons_path')"
    )
    .scalar::<bool>()
    .await?
    .unwrap_or(false);

    if exists {
        tx.query("update `website_settings` set `value` = '/gamedata/c_images/catalogue', `comment` = 'Path to catalog icons' where `key` = 'catalog_icons_path' limit 1").update().await?;
    } else {
        tx.query("insert into `website_settings` (`key`, `value`, `comment`) values ('catalog_icons_path', '/gamedata/c_images/catalogue', 'Path to catalog icons')").statement().await?;
    }

    Ok(())
}

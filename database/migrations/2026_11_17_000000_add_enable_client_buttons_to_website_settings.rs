use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("insert ignore into `website_settings` (`key`, `value`, `comment`) values ('enable_client_buttons', 0, 'Shows the home, reload, fullscreen and online count buttons in the client (0 = off, 1 = on)')").statement().await?;

    Ok(())
}

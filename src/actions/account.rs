use laravel::db;
use laravel::model::update;
use laravel::validation::invalid;

use crate::models::User;
use crate::services::rcon;

/// Saves the mail and motto as PHP `UpdateAccountSettings` does. Without the emulator an online
/// player must sign out first, because the hotel holds their motto in memory.
pub async fn update(
    user: &mut User,
    mail: String,
    motto: Option<String>,
    username: Option<&str>,
) -> laravel::Result<()> {
    let connected = rcon::is_connected().await;

    if !connected && user.online.unwrap_or_default() {
        invalid!(account => "You must be offline to change your account settings");
    }

    let motto = motto.unwrap_or_default();
    let motto_changed = user.motto.as_deref() != Some(motto.as_str());

    db::transaction(async |_| {
        if connected && motto_changed {
            rcon::reload_motto(user.id, &motto).await?;
        }

        update!(user {
            mail: Some(mail),
            motto: Some(motto),
        })
        .await?;

        Ok(())
    })
    .await?;

    if username.is_some_and(|username| username != user.username) {
        invalid!(username => "You are not allowed to change your username");
    }

    Ok(())
}

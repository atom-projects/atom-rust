use laravel::http::client;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use regex::Regex;
use serde_json::json;
use url::Url;

use crate::models::Settings;

const MAX_URL_LENGTH: usize = 2048;

/// Tells the configured Discord webhook about a new registration.
#[derive(Queueable)]
pub struct SendRegisteredUserWebhook {
    pub username: String,
    pub ip: String,
    pub email: String,
}

#[job(tries = 3, backoff = [10.seconds(), 60.seconds(), 300.seconds()])]
impl SendRegisteredUserWebhook {
    async fn handle(self) -> laravel::Result<()> {
        let settings = Settings::load().await?;
        let Some(url) = settings
            .get("discord_webhook_url")
            .filter(|url| is_discord_webhook(url))
        else {
            tracing::error!("Discord registration webhook URL is missing or invalid.");

            return Ok(());
        };

        let response = client::post(url)
            .json(json!({
                "username": format!("{} Bot", settings.get("hotel_name").unwrap_or_default()),
                "content": format!(
                    "User: {} has just registered, with the IP: {} and E-mail: {}",
                    self.username, self.ip, self.email
                ),
            }))
            .timeout(10.seconds())
            .retry(3, 200.milliseconds())
            .await;

        match response {
            Ok(response) if response.successful() => Ok(()),
            Ok(response) => {
                tracing::warn!(status = %response.status(), "Discord registration webhook returned an error.");

                Err(laravel::Error::msg("Discord registration webhook delivery failed."))
            }
            Err(error) => {
                tracing::warn!(%error, "Discord registration webhook delivery failed.");

                Err(laravel::Error::msg("Discord registration webhook delivery failed."))
            }
        }
    }
}

/// The same check as PHP `DiscordWebhookUrl::isValid`.
pub fn is_discord_webhook(url: &str) -> bool {
    if url.len() > MAX_URL_LENGTH {
        return false;
    }
    let Ok(parsed) = Url::parse(url) else {
        return false;
    };
    let host = parsed.host_str().unwrap_or_default().to_lowercase();
    let is_discord = ["discord.com", "discordapp.com"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")));
    let has_forbidden_parts = !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.port().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some();
    let path = Regex::new(r"\A/api(?:/v\d+)?/webhooks/\d+/[A-Za-z0-9._-]+/?\z").expect("valid pattern");

    parsed.scheme() == "https" && !has_forbidden_parts && is_discord && path.is_match(parsed.path())
}

use laravel::cache;
use laravel::config::Section;
use laravel::http::client::{self, Backoff};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::config::client::VoteConfig;
use crate::models::Settings;
use crate::support::php;

/// A vote site that answers the `/legacy/validate` IP check and serves a `/servers/{name}/vote` page.
enum VoteSite {
    FindRetros,
    HabboRetros,
}

impl VoteSite {
    /// Reads the `vote_site` setting. An unknown, non-empty value uses FindRetros and is logged at most
    /// once every 10 minutes.
    async fn from_setting(value: Option<&str>) -> laravel::Result<Self> {
        let value = value.unwrap_or_default().trim().to_lowercase();

        match value.as_str() {
            "habboretros" => Ok(Self::HabboRetros),
            "" | "findretros" => Ok(Self::FindRetros),
            _ => {
                if cache::add("website-setting-refused:vote_site", true, 10.minutes()).await? {
                    tracing::warn!(value, "Unknown `vote_site` setting; using FindRetros.");
                }

                Ok(Self::FindRetros)
            }
        }
    }

    fn key(&self) -> &'static str {
        match self {
            Self::FindRetros => "findretros",
            Self::HabboRetros => "habboretros",
        }
    }

    fn base_url(&self) -> &'static str {
        match self {
            Self::FindRetros => "https://findretros.com",
            Self::HabboRetros => "https://habboretros.com",
        }
    }
}

/// Answers 403 with the vote page address when the vote site says the player has not voted in the last
/// 24 hours.
#[middleware]
pub async fn require_vote(config: Section<VoteConfig>, request: Request, next: Next) -> laravel::Result<Response> {
    if !config.enabled() {
        return Ok(next.run(request).await);
    }

    let Some(name) = config.name() else {
        if cache::add("vote-site-name-missing", true, 10.minutes()).await? {
            tracing::warn!("The vote check is on, but VOTE_SITE_NAME is not set. Players enter without a vote.");
        }

        return Ok(next.run(request).await);
    };

    let settings = Settings::load().await?;
    let site = VoteSite::from_setting(settings.get("vote_site")).await?;

    if has_voted(&site, name, &request).await? {
        return Ok(next.run(request).await);
    }

    Ok((
        StatusCode::FORBIDDEN,
        Json(json!({
            "code": "vote_required",
            "message": "Please vote before entering the hotel.",
            "vote_url": vote_url(&site, name),
        })),
    )
        .into_response())
}

async fn has_voted(site: &VoteSite, name: &str, request: &Request) -> laravel::Result<bool> {
    let ip = request.ip().to_string();
    let cache_key = format!(
        "voted.{}.{}.{ip}",
        site.key(),
        hex::encode(Sha256::digest(name.as_bytes()))
    );

    if matches!(ip.as_str(), "127.0.0.1" | "::1") || cache::has(&cache_key).await? {
        return Ok(true);
    }

    let url = format!(
        "{}/legacy/validate?user={}&ip={}",
        site.base_url(),
        php::raw_url_encode(name),
        php::raw_url_encode(&ip)
    );
    let response = client::get(url)
        .accept("text/plain")
        .timeout(10.seconds())
        .retry(3, Backoff::exponential(200.milliseconds()))
        .await;

    let response = match response {
        Ok(response) => response,
        Err(client::Error::Connection(_)) => {
            tracing::warn!("Vote site verification was unavailable.");

            return Ok(true);
        }
        Err(client::Error::Status(response)) => {
            tracing::warn!(status = %response.status(), "Vote site verification returned an error.");

            return Ok(true);
        }
        Err(error) => return Err(error.into()),
    };

    match response.text().trim() {
        "2" => {
            cache::put(&cache_key, true, 30.minutes()).await?;

            Ok(true)
        }
        "3" => Ok(false),
        _ => {
            tracing::warn!("Vote site verification gave an unknown answer.");

            Ok(true)
        }
    }
}

fn vote_url(site: &VoteSite, name: &str) -> String {
    format!(
        "{}/servers/{}/vote?minimal=1&return=1",
        site.base_url(),
        php::raw_url_encode(name)
    )
}

use laravel::cache;
use laravel::config::Section;
use laravel::http::client::{self, Backoff};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::validation::Sometimes;
use serde_json::json;

use crate::config::client::FindRetrosConfig;
use crate::support::php;

#[laravel::input]
struct VoteBypass {
    novote: Sometimes<Option<serde_json::Value>>,
}

/// Sends players who have not voted on FindRetros today to the vote page before they enter the hotel.
#[middleware]
pub async fn find_retros_vote(
    config: Section<FindRetrosConfig>,
    mut request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !config.enabled || has_voted(&config, &mut request).await? {
        return Ok(next.run(request).await);
    }

    Ok((
        StatusCode::FORBIDDEN,
        Json(json!({
            "code": "vote_required",
            "message": "Please vote before entering the hotel.",
            "vote_url": vote_url(&config),
        })),
    )
        .into_response())
}

async fn has_voted(config: &FindRetrosConfig, request: &mut Request) -> laravel::Result<bool> {
    let ip = request.ip().to_string();
    let cache_key = format!("voted.{ip}");

    if ip == "127.0.0.1" || asks_to_skip(request).await? || cache::has(&cache_key).await? {
        return Ok(true);
    }

    let response = client::get(format!("{}/validate.php", config.api.trim_end_matches('/')))
        .query([("user", config.name.as_str()), ("ip", ip.as_str())])
        .accept("text/plain")
        .timeout(10.seconds())
        .retry(3, Backoff::exponential(200.milliseconds()))
        .await;

    let response = match response {
        Ok(response) => response,
        Err(client::Error::Connection(_)) => {
            tracing::warn!("FindRetros verification was unavailable.");

            return Ok(true);
        }
        Err(client::Error::Status(response)) => {
            tracing::warn!(status = %response.status(), "FindRetros verification returned an error.");

            return Ok(true);
        }
        Err(error) => return Err(error.into()),
    };

    if matches!(response.text().trim(), "1" | "2") {
        cache::put(&cache_key, true, 30.minutes()).await?;

        return Ok(true);
    }

    Ok(false)
}

async fn asks_to_skip(request: &mut Request) -> laravel::Result<bool> {
    let in_query = request
        .uri()
        .query()
        .unwrap_or_default()
        .split('&')
        .any(|pair| pair.split('=').next() == Some("novote"));
    if in_query {
        return Ok(true);
    }

    request.load_input().await?;
    let bypass: VoteBypass = request.parse()?;

    Ok(!bypass.novote.is_missing())
}

fn vote_url(config: &FindRetrosConfig) -> String {
    format!(
        "{}/servers/{}/vote?minimal=1&return=1",
        config.api.trim_end_matches('/'),
        php::raw_url_encode(&config.name)
    )
}

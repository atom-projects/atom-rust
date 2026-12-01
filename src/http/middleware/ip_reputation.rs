use laravel::auth::Auth;
use laravel::cache;
use laravel::config::Section;
use laravel::http::client::{self, Backoff};
use laravel::http::{Next, middleware};
use laravel::model::create;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::client::IpDataConfig;
use crate::models::{IpBlacklist, IpWhitelist, Settings, User};
use crate::support::permissions;

const IGNORED_THREATS: [&str; 5] = ["blocklists", "is_icloud_relay", "is_datacenter", "is_tor", "is_proxy"];

#[derive(Serialize, Deserialize)]
struct Reputation {
    asn: String,
    threat: bool,
}

/// Keeps known attackers, and IPs or networks on the blacklist, out of the hotel.
#[middleware]
pub async fn vpn_checker(
    auth: Auth<User>,
    ipdata: Section<IpDataConfig>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let settings = Settings::load().await?;
    let ip = request.ip().to_string();

    if should_skip(&settings, auth.user().await?, &ip).await? {
        return Ok(next.run(request).await);
    }
    if IpBlacklist::query()
        .filter(IpBlacklist::ip_address.eq(&ip))
        .exists()
        .await?
    {
        return Ok(restricted());
    }

    let Some(api_key) = settings.get("ipdata_api_key").filter(|key| !key.is_empty()) else {
        return Ok(next.run(request).await);
    };
    let reputation = reputation(&ipdata, &ip, api_key).await?;

    let asn_whitelisted = IpWhitelist::query()
        .filter(IpWhitelist::asn.eq(&reputation.asn) & IpWhitelist::whitelist_asn.eq(true))
        .exists()
        .await?;
    if asn_whitelisted {
        return Ok(next.run(request).await);
    }

    let asn_blacklisted = IpBlacklist::query()
        .filter(IpBlacklist::asn.eq(&reputation.asn) & IpBlacklist::blacklist_asn.eq(true))
        .exists()
        .await?;
    if asn_blacklisted {
        return Ok(restricted());
    }

    if reputation.threat {
        if !IpBlacklist::query()
            .filter(IpBlacklist::ip_address.eq(&ip))
            .exists()
            .await?
        {
            create!(IpBlacklist {
                ip_address: &ip,
                asn: None::<String>
            })
            .await?;
        }

        return Ok(restricted());
    }

    Ok(next.run(request).await)
}

async fn should_skip(settings: &Settings, user: Option<User>, ip: &str) -> laravel::Result<bool> {
    if settings.get("vpn_block_enabled") == Some("0") || settings.get("ipdata_api_key") == Some("ADD-API-KEY-HERE") {
        return Ok(true);
    }
    if let Some(user) = user
        && permissions::allows(&user, "bypass_vpn").await?
    {
        return Ok(true);
    }

    IpWhitelist::query()
        .filter(IpWhitelist::ip_address.eq(ip))
        .exists()
        .await
}

/// Caches only the verdict, so list changes still apply on the next request. A failed lookup
/// lets the player in, but only for a minute.
async fn reputation(ipdata: &IpDataConfig, ip: &str, api_key: &str) -> laravel::Result<Reputation> {
    let cache_key = format!("ip_reputation:{ip}");

    if let Ok(Some(cached)) = cache::get::<Reputation>(&cache_key).await {
        return Ok(cached);
    }

    let (reputation, ttl) = match lookup(ipdata, ip, api_key).await? {
        Some(payload) => (
            Reputation {
                asn: asn(&payload),
                threat: is_threat(&payload),
            },
            12.hours(),
        ),
        None => (
            Reputation {
                asn: String::new(),
                threat: false,
            },
            1.minute(),
        ),
    };

    cache::put(&cache_key, &reputation, ttl).await?;

    Ok(reputation)
}

async fn lookup(ipdata: &IpDataConfig, ip: &str, api_key: &str) -> laravel::Result<Option<Value>> {
    let response = client::get(format!("{}/{{ip}}", ipdata.api.trim_end_matches('/')))
        .url_parameters([("ip", ip)])
        .query([("api-key", api_key)])
        .accept_json()
        .timeout(10.seconds())
        .retry(3, Backoff::exponential(200.milliseconds()))
        .await;

    match response {
        Ok(response) if response.status() == 200 => Ok(response.json::<Value>().ok().filter(Value::is_object)),
        Ok(_) | Err(client::Error::Connection(_) | client::Error::Status(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn asn(payload: &Value) -> String {
    match &payload["asn"]["asn"] {
        Value::String(asn) => asn.clone(),
        Value::Number(asn) => asn.to_string(),
        _ => String::new(),
    }
}

fn is_threat(payload: &Value) -> bool {
    payload["threat"].as_object().is_some_and(|threat| {
        threat
            .iter()
            .any(|(flag, value)| !IGNORED_THREATS.contains(&flag.as_str()) && *value == Value::Bool(true))
    })
}

fn restricted() -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({
            "code": "ip_restricted",
            "message": "Your IP has been restricted - If you think this is a mistake, you can contact us on our Discord.",
        })),
    )
        .into_response()
}

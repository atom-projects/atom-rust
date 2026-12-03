mod api_errors;
mod api_limit;
mod find_retros;
mod guest_only;
mod installer;
mod ip_reputation;

use crate::models::{Ban, Settings, User};
use crate::support::permissions;
pub use find_retros::find_retros_vote;
pub use ip_reputation::vpn_checker;
use laravel::auth::Auth;
use laravel::cache;
mod cross_origin;

use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::json;

pub use api_errors::api_error_codes;
pub use api_limit::api_throttle;
pub use guest_only::guest;
pub use installer::{code_matches, installer_unlocked, is_unlocked, unlock};

const DEFAULT_MAINTENANCE_RANK: u32 = 5;

pub use cross_origin::legacy_cors;

#[middleware]
pub async fn maintenance(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let settings = Settings::load().await?;

    if settings.is_truthy("maintenance_enabled") && !can_bypass_maintenance(&auth, &settings).await? {
        return Ok(denied(
            StatusCode::SERVICE_UNAVAILABLE,
            "maintenance",
            "The hotel is under maintenance.",
        ));
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn check_ban(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let ip = request.ip().to_string();
    let ip_banned = cache::remember(&format!("bans:ip:{ip}"), 45.seconds(), async || {
        Ok(Ban::active_for_ip(&ip).await?.is_some())
    })
    .await?;

    let banned = match auth.user().await? {
        Some(user) if !ip_banned => {
            cache::remember(&format!("bans:user:{}", user.id), 45.seconds(), async || {
                Ok(Ban::active_for_user(&user).await?.is_some())
            })
            .await?
        }
        _ => ip_banned,
    };

    if banned {
        return Ok(denied(
            StatusCode::FORBIDDEN,
            "account_banned",
            "This account or address is banned.",
        ));
    }

    Ok(next.run(request).await)
}

#[middleware]
pub async fn force_staff_two_factor(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if let Some(user) = auth.user().await?
        && Settings::load().await?.requires_two_factor(&user).await?
    {
        return Ok(denied(
            StatusCode::FORBIDDEN,
            "two_factor_required",
            "Two-factor authentication must be configured.",
        ));
    }

    Ok(next.run(request).await)
}

async fn can_bypass_maintenance(auth: &Auth<User>, settings: &Settings) -> laravel::Result<bool> {
    let min_rank = Some(settings.number("min_maintenance_login_rank"))
        .filter(|rank| *rank > 0)
        .unwrap_or(DEFAULT_MAINTENANCE_RANK);

    match auth.user().await? {
        Some(user) => Ok(permissions::rank(&user).await? >= min_rank),
        None => Ok(false),
    }
}

fn denied(status: StatusCode, code: &str, message: &str) -> Response {
    (status, Json(json!({ "code": code, "message": message }))).into_response()
}

use laravel::auth::Auth;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Ban, BanType, User};
use crate::support::Data;

#[derive(Serialize)]
pub struct ActiveBan {
    #[serde(rename = "type")]
    kind: BanType,
    ban_reason: String,
    ban_expire: Option<i64>,
}

pub async fn show(auth: Auth<User>, request: Request) -> laravel::Result<Response> {
    let mut ban = Ban::active_for_ip(&request.ip().to_string()).await?;

    if ban.is_none()
        && let Some(user) = auth.user().await?
    {
        ban = Ban::active_for_user(&user).await?;
    }

    let ban = ban.map(|ban| ActiveBan {
        kind: ban.bantype,
        ban_reason: ban.reason,
        ban_expire: ban.expire.map(|expire| expire.as_second()),
    });

    Ok(Json(Data::new(ban)).with_header("cache-control", "no-store, private"))
}

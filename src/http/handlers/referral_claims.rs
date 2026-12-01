use laravel::auth::Authenticated;
use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::referrals::{self, Claim};
use crate::models::User;

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    match referrals::claim(&user, &request.ip().to_string()).await? {
        Claim::Claimed => Ok(StatusCode::NO_CONTENT.into_response()),
        Claim::NotEnoughReferrals => {
            invalid!(referrals => "You do not have enough referrals to claim your reward");
        }
        Claim::PlayerOnline => Ok((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "code": "integration_unavailable",
                "message": "The integration could not complete this request.",
            })),
        )
            .into_response()),
    }
}

use laravel::auth::Authenticated;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::referrals::{self, Claim};
use crate::http::integration;
use crate::models::User;

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    match referrals::claim(&user, &request.ip().to_string()).await {
        Err(error) => integration::rescue(error),
        Ok(Claim::Claimed) => Ok(NoContent.into_response()),
        Ok(Claim::NotEnoughReferrals) => {
            invalid!(referrals => "You do not have enough referrals to claim your reward");
        }
    }
}

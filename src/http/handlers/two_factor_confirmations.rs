use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::{Rules, ValidatesRequest, invalid};
use serde::Serialize;

use crate::actions::two_factor;
use crate::models::User;
use crate::rules::with_captcha;
use crate::support::Data;

#[laravel::input]
pub struct Confirmation {
    #[validate(required, min_length(6), max_length(6))]
    code: String,
}

impl ValidatesRequest for Confirmation {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(with_captcha(rules, request.ip()))
    }
}

#[derive(Serialize)]
pub struct Confirmed {
    enabled: bool,
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    Valid(confirmation): Valid<Confirmation>,
) -> laravel::Result<Json<Data<Confirmed>>> {
    if !two_factor::confirm(&mut user, &confirmation.code).await? {
        invalid!(code => "The provided two factor authentication code was invalid.");
    }

    Ok(Json(Data::new(Confirmed { enabled: true })))
}

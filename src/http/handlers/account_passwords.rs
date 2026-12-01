use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::actions::passwords;
use crate::models::User;
use crate::rules::{CurrentPassword, with_captcha};

#[laravel::input]
pub struct PasswordChange {
    #[validate(required, password(min = 12, mixed_case, numbers, symbols), confirmed)]
    password: Password,
}

impl ValidatesRequest for PasswordChange {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let rules = with_captcha(rules, request.ip());
        let Some(user) = request.user::<User>().await? else {
            return Ok(rules);
        };

        Ok(rules.field(
            "current_password",
            [Rule::required(), Rule::custom(CurrentPassword(user))],
        ))
    }
}

pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    Valid(change): Valid<PasswordChange>,
) -> laravel::Result<NoContent> {
    auth.update_password(&change.password).await?;
    passwords::revoke_credentials(&user).await?;

    Ok(NoContent)
}

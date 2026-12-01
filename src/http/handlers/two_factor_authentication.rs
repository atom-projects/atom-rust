use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::{IntoResponse, NoContent};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde_json::json;

use crate::actions::two_factor;
use crate::config::account::Account as AccountConfig;
use crate::models::User;
use crate::rules::CurrentPassword;
use crate::support::{Data, password_confirmation};

#[laravel::input]
pub struct PasswordConfirmation {}

impl ValidatesRequest for PasswordConfirmation {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let Some(user) = request.user::<User>().await? else {
            return Ok(rules);
        };

        Ok(rules.field(
            "current_password",
            [
                Rule::required(),
                Rule::custom(CurrentPassword(user)).message("The password is incorrect."),
            ],
        ))
    }
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    session: Session,
    config: Section<AccountConfig>,
) -> laravel::Result<Response> {
    if password_confirmation::seconds_since(&session) > config.password_timeout_seconds {
        return Ok((
            StatusCode::LOCKED,
            Json(json!({
                "code": "password_confirmation_required",
                "message": "Password confirmation required.",
            })),
        )
            .into_response());
    }

    setup_response(&user)
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(_): Valid<PasswordConfirmation>,
) -> laravel::Result<Response> {
    two_factor::enable(&mut user).await?;

    password_confirmation::confirm(&session);

    setup_response(&user)
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_): Valid<PasswordConfirmation>,
) -> laravel::Result<NoContent> {
    two_factor::disable(&mut user).await?;

    Ok(NoContent)
}

fn setup_response(user: &User) -> laravel::Result<Response> {
    Ok(Json(Data::new(two_factor::setup(user)?)).with_header("cache-control", "no-store"))
}

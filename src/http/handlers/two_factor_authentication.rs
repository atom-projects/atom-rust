use laravel::auth::Authenticated;
use laravel::http::{IntoResponse, NoContent};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::actions::two_factor;
use crate::models::User;
use crate::rules::CurrentPassword;
use crate::support::Data;

const PASSWORD_CONFIRMATION_SECONDS: i64 = 10_800;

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

pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let confirmed_at: i64 = session.get("auth.password_confirmed_at").unwrap_or(0);

    if now() - confirmed_at > PASSWORD_CONFIRMATION_SECONDS {
        laravel::abort!(423, "Password confirmation required.");
    }

    setup_response(&user)
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(_): Valid<PasswordConfirmation>,
) -> laravel::Result<Response> {
    two_factor::enable(&mut user).await?;

    session.put("auth.password_confirmed_at", now());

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

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

use laravel::auth::Authenticated;
use laravel::hash::Password;
use laravel::http::{IntoResponse, NoContent};
use laravel::prelude::*;

use crate::actions::two_factor;
use crate::models::User;
use crate::support::Data;

const PASSWORD_CONFIRMATION_SECONDS: i64 = 10_800;

#[laravel::input]
#[validate(authenticated)]
pub struct CurrentPassword {
    #[validate(required, current_password)]
    current_password: Password,
}

pub async fn show(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Response> {
    let confirmed_at: i64 = session.get("auth.password_confirmed_at").unwrap_or(0);

    if now() - confirmed_at > PASSWORD_CONFIRMATION_SECONDS {
        laravel::abort!(423, "Password confirmation required.");
    }

    Ok(setup_response(&user)?)
}

pub async fn store(
    Authenticated(mut user): Authenticated<User>,
    session: Session,
    Valid(_): Valid<CurrentPassword>,
) -> laravel::Result<Response> {
    two_factor::enable(&mut user).await?;

    session.put("auth.password_confirmed_at", now());

    setup_response(&user)
}

pub async fn destroy(
    Authenticated(mut user): Authenticated<User>,
    Valid(_): Valid<CurrentPassword>,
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

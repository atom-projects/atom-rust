use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::hash::Password;
use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::passwords;
use crate::config::account::Account as AccountConfig;
use crate::models::User;
use crate::support::password_confirmation;

#[laravel::input]
#[validate(authenticated)]
pub struct Confirmation {
    password: Option<Password>,
}

#[laravel::query]
pub struct Window {
    seconds: Option<String>,
}

/// PHP Fortify's `ConfirmedPasswordStatusController`.
pub async fn show(
    session: Session,
    config: Section<AccountConfig>,
    Query(window): Query<Window>,
) -> laravel::Result<Response> {
    let elapsed = password_confirmation::seconds_since(&session);
    let confirmed = match window.seconds.as_deref() {
        Some(seconds) => is_less_than(elapsed, seconds),
        None => elapsed < config.password_timeout_seconds,
    };

    let response = Json(json!({ "confirmed": confirmed })).into_response();

    if confirmed && elapsed != 0 {
        return Ok(response.with_header("x-retry-after", elapsed.to_string()));
    }

    Ok(response)
}

/// PHP Fortify's `ConfirmablePasswordController`. Like Fortify, it never rehashes the password.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(confirmation): Valid<Confirmation>,
) -> laravel::Result<Response> {
    let password = confirmation.password.as_ref().map_or("", Password::as_str);

    if !passwords::matches(user.password.as_str(), password).await {
        invalid!(password => "The provided password was incorrect.");
    }

    password_confirmation::confirm(&session);

    Ok((StatusCode::CREATED, Json("")).into_response())
}

/// Compares like PHP 8's `<` between an int and a string: as numbers when the string is numeric,
/// otherwise as text.
fn is_less_than(elapsed: i64, seconds: &str) -> bool {
    match numeric(seconds) {
        Some(seconds) => (elapsed as f64) < seconds,
        None => elapsed.to_string().as_str() < seconds,
    }
}

fn numeric(value: &str) -> Option<f64> {
    let value = value.trim();
    let is_number = value
        .chars()
        .all(|character| character.is_ascii_digit() || matches!(character, '.' | 'e' | 'E' | '+' | '-'));

    if is_number { value.parse().ok() } else { None }
}

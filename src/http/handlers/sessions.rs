use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{Rules, ValidRequest, ValidatesRequest, invalid};
use serde::Serialize;

use crate::actions::passwords;
use crate::models::User;
use crate::rules::with_captcha;

#[laravel::input]
pub struct Login {
    #[validate(required)]
    username: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

impl ValidatesRequest for Login {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(with_captcha(rules, request.ip()))
    }
}

#[derive(Serialize)]
pub struct LoggedIn {
    two_factor: bool,
}

pub async fn store(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Json<LoggedIn>> {
    let limit = Limit::per_minute(5);
    let ip = login.request().ip();
    let named = User::first_where(User::username.eq(&login.username)).await?;
    // The username column ignores accents and case, so the limit follows the account and not the spelling.
    let key = match &named {
        Some(user) => format!("login:user:{}|{ip}", user.id),
        None => format!("login:name:{}|{ip}", login.username.to_lowercase()),
    };

    rate_limit::check(&key, limit).await??;

    let Some(user) = passwords::attempt(named, &login.password).await? else {
        rate_limit::hit(&key, limit).await?;

        invalid!(username => "These credentials do not match our records.");
    };

    rate_limit::clear(&key).await?;

    if user.has_two_factor() {
        session.put("login.id", user.id);
        session.put("login.remember", login.remember);

        return Ok(Json(LoggedIn { two_factor: true }));
    }

    auth.login(&user).remember(login.remember).await?;

    Ok(Json(LoggedIn { two_factor: false }))
}

pub async fn destroy(auth: Auth<User>) -> laravel::Result<NoContent> {
    auth.logout().await?;

    Ok(NoContent)
}

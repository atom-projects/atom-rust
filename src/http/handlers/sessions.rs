use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};
use serde::Serialize;

use crate::actions::passwords;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required)]
    username: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[derive(Serialize)]
pub struct LoggedIn {
    two_factor: bool,
}

pub async fn store(auth: Auth<User>, session: Session, login: ValidRequest<Login>) -> laravel::Result<Json<LoggedIn>> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.username.to_lowercase(), login.request().ip());

    rate_limit::check(&key, limit).await??;

    let Some(user) = validated_user(&auth, &login).await? else {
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

async fn validated_user(auth: &Auth<User>, login: &Login) -> laravel::Result<Option<User>> {
    if let Some(user) = auth.validate(&login.username, &login.password).await? {
        return Ok(Some(user));
    }

    let Some(user) = User::first_where(User::username.eq(&login.username)).await? else {
        return Ok(None);
    };

    if !passwords::verify_legacy(&user, &login.password).await? {
        return Ok(None);
    }

    User::find(user.id).await
}

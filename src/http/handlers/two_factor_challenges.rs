use laravel::auth::Auth;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::two_factor;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    code: Option<String>,
    recovery_code: Option<String>,
}

pub async fn store(
    auth: Auth<User>,
    session: Session,
    Valid(challenge): Valid<Challenge>,
) -> laravel::Result<NoContent> {
    let Some(user) = challenged_user(&session).await? else {
        invalid!(code => "Invalid Two Factor Authentication code");
    };

    let limit = Limit::per_minute(5);
    let key = format!("two-factor:{}", user.id);

    rate_limit::check(&key, limit).await??;
    rate_limit::hit(&key, limit).await?;

    if !is_passed(&user, &challenge).await? {
        invalid!(code => "Invalid Two Factor Authentication code");
    }

    let remember = session.get("login.remember").unwrap_or(false);
    session.forget("login");
    auth.login(&user).remember(remember).await?;

    Ok(NoContent)
}

async fn challenged_user(session: &Session) -> laravel::Result<Option<User>> {
    let Some(id) = session.get::<i32>("login.id") else {
        return Ok(None);
    };

    Ok(User::find(id).await?.filter(User::has_two_factor))
}

async fn is_passed(user: &User, challenge: &Challenge) -> laravel::Result<bool> {
    if let Some(recovery_code) = &challenge.recovery_code
        && two_factor::redeem_recovery_code(user, recovery_code).await?
    {
        return Ok(true);
    }

    match &challenge.code {
        Some(code) => two_factor::accepts_code(user, code).await,
        None => Ok(false),
    }
}

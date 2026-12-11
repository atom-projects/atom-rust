use laravel::config::Section;
use laravel::db::{self, col};
use laravel::hash::Password;
use laravel::http::IntoResponse;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Rules, ValidatesRequest};
use serde_json::json;

use crate::actions::passwords;
use crate::config::account::Account;
use crate::models::User;
use crate::rules::with_captcha;

#[laravel::input]
pub struct NewPassword {
    #[validate(required, password(min = 12, mixed_case, numbers, symbols), confirmed)]
    password: Password,
}

impl ValidatesRequest for NewPassword {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(with_captcha(rules, request.ip()))
    }
}

pub async fn store(
    Params(token): Params<String>,
    config: Section<Account>,
    Valid(form): Valid<NewPassword>,
) -> laravel::Result<Response> {
    let token = passwords::hash_reset_token(&token);
    let reset: Option<(String, Timestamp)> = db::table("website_password_resets")
        .select(["email", "created_at"])
        .filter(col("token").eq(&token))
        .first()
        .await?;

    let lifetime = config.password_reset_minutes.minutes();
    let user = match reset {
        Some((email, created_at)) if !created_at.plus(lifetime).is_past() => {
            User::first_where(User::mail.eq(email)).await?
        }
        _ => None,
    };

    let Some(user) = user else {
        delete(&token).await?;

        return Ok((
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "code": "invalid_reset_token", "message": "This token has expired!" })),
        )
            .into_response());
    };

    passwords::change(&user, &form.password).await?;
    delete(&token).await?;

    Ok(Json(json!({ "message": "Your password has been successfully reset!" })).into_response())
}

async fn delete(token: &str) -> laravel::Result<()> {
    db::table("website_password_resets")
        .filter(col("token").eq(token))
        .delete()
        .await?;

    Ok(())
}

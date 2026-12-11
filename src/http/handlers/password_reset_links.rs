use laravel::config::Section;
use laravel::db::{self, col, values};
use laravel::prelude::*;
use laravel::validation::{Rules, ValidatesRequest};
use laravel::{mail, str};
use serde_json::{Value, json};

use crate::actions::passwords;
use crate::config::account::Account;
use crate::mail::ResetPassword;
use crate::models::User;
use crate::rules::with_captcha;

#[laravel::input]
pub struct ResetLinkRequest {
    #[validate(required, email)]
    mail: String,
}

impl ValidatesRequest for ResetLinkRequest {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(with_captcha(rules, request.ip()))
    }
}

/// Answers the same whether or not the mail belongs to a player, so nobody can probe for accounts.
pub async fn store(config: Section<Account>, Valid(form): Valid<ResetLinkRequest>) -> laravel::Result<Json<Value>> {
    if User::query().filter(User::mail.eq(&form.mail)).exists().await? && !recently_sent(&form.mail).await? {
        let token = str::uuid().to_string();

        db::table("website_password_resets")
            .filter(col("email").eq(&form.mail))
            .delete()
            .await?;
        db::table("website_password_resets")
            .insert(values! {
                email: &form.mail,
                token: passwords::hash_reset_token(&token),
                created_at: laravel::now().timestamp(),
            })
            .await?;

        let url = config.frontend_page(&format!("/reset-password/{token}"));
        mail::to(form.mail.as_str()).queue(ResetPassword { token, url }).await?;
    }

    Ok(Json(json!({ "message": "We have e-mailed your password reset link!" })))
}

/// One link a minute per address, as PHP's password broker throttle allows, so nobody can flood a mailbox.
async fn recently_sent(mail: &str) -> laravel::Result<bool> {
    let since = laravel::now().minus(1.minutes()).timestamp();

    db::table("website_password_resets")
        .filter(col("email").eq(mail) & col("created_at").gt(since))
        .exists()
        .await
}

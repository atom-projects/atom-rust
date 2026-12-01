use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::http::Created;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::actions::registration::{self, NewPlayer};
use crate::models::{Settings, User};
use crate::rules::{BetaCode, UsernameFormat, Wordfilter, with_captcha};

#[laravel::input]
pub struct Registration {
    #[validate(required, max_length(125), UsernameFormat, unique(User::username), Wordfilter)]
    username: String,
    #[validate(required, email, max_length(255), unique(User::mail))]
    mail: String,
    #[validate(required, password(min = 12, mixed_case, numbers, symbols), confirmed)]
    password: Password,
    #[validate(BetaCode)]
    beta_code: Option<String>,
    #[validate(max_length(255))]
    referral_code: Option<String>,
    #[validate(required, accepted)]
    terms: bool,
    #[serde(default)]
    remember: bool,
}

impl ValidatesRequest for Registration {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let rules = with_captcha(rules, request.ip());

        if Settings::load().await?.get("requires_beta_code") == Some("1") {
            return Ok(rules.field("beta_code", [Rule::required()]));
        }

        Ok(rules)
    }
}

/// Checks that registration is open before validating, as PHP `CreateNewUser` does.
pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<Created<&'static str>> {
    registration::ensure_open(&Settings::load().await?).await?;

    let ip = request.ip().to_string();
    let form: Registration = request.validate().await?;

    let user = registration::register(NewPlayer {
        username: &form.username,
        mail: &form.mail,
        password: &form.password,
        beta_code: form.beta_code.as_deref(),
        referral_code: form.referral_code.as_deref(),
        ip: &ip,
    })
    .await?;

    auth.login(&user).remember(form.remember).await?;

    Ok(Created(""))
}

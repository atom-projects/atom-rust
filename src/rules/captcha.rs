use std::net::IpAddr;

use laravel::http::client::{self, Error};
use laravel::prelude::*;
use laravel::validation::{Field, Rule, RuleError, Rules, ValidationRule};
use serde::Deserialize;

use crate::config::account::Account;
use crate::config::hotel::Captcha as SiteKeys;
use crate::models::Settings;
use crate::support::php_values;

const RECAPTCHA_URL: &str = "https://www.google.com/recaptcha/api/siteverify";
const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
const TURNSTILE_MAX_TOKEN_LENGTH: usize = 2048;

/// Adds the Google reCAPTCHA and Cloudflare Turnstile checks that PHP runs on public forms.
pub fn with_captcha(rules: Rules, ip: IpAddr) -> Rules {
    rules
        .field("g-recaptcha-response", [Rule::custom(Recaptcha(ip))])
        .field("cf-turnstile-response", [Rule::custom(Turnstile(ip))])
}

/// A captcha counts as enabled only when its setting is on and both of its keys are set, so the
/// frontend shows the widget exactly when the server can verify it.
pub fn recaptcha_enabled(settings: &Settings) -> bool {
    recaptcha_secret(settings).is_some()
}

pub fn turnstile_enabled(settings: &Settings) -> bool {
    turnstile_secret(settings).is_some()
}

fn recaptcha_secret(settings: &Settings) -> Option<String> {
    let site_key = laravel::config().section::<SiteKeys>().recaptcha_site_key.clone();
    let secret = laravel::config().section::<Account>().recaptcha_secret_key.clone();

    enabled_secret(settings, "google_recaptcha_enabled", site_key, secret)
}

fn turnstile_secret(settings: &Settings) -> Option<String> {
    let site_key = laravel::config().section::<SiteKeys>().turnstile_site_key.clone();
    let secret = laravel::config().section::<Account>().turnstile_secret_key.clone();

    enabled_secret(settings, "cloudflare_turnstile_enabled", site_key, secret)
}

fn enabled_secret(
    settings: &Settings,
    setting: &str,
    site_key: Option<String>,
    secret: Option<String>,
) -> Option<String> {
    if !php_values::is_on(settings.get(setting)) {
        return None;
    }

    let configured = |key: &Option<String>| key.as_deref().is_some_and(|key| !key.trim().is_empty());

    (configured(&site_key) && configured(&secret))
        .then_some(secret)
        .flatten()
}

fn skip_unconfigured(settings: &Settings, setting: &str) -> Result<(), RuleError> {
    if php_values::is_on(settings.get(setting)) {
        tracing::warn!(
            setting,
            "A captcha is enabled in website_settings but its site key or secret key is not configured; skipping captcha verification."
        );
    }

    Ok(())
}

#[derive(Deserialize)]
struct Verification {
    #[serde(default)]
    success: bool,
    #[serde(default, rename = "error-codes")]
    error_codes: Vec<String>,
}

pub struct Recaptcha(pub IpAddr);

impl ValidationRule for Recaptcha {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let settings = Settings::load().await?;
        let Some(secret) = recaptcha_secret(&settings) else {
            return skip_unconfigured(&settings, "google_recaptcha_enabled");
        };
        let Some(token) = filled(field) else {
            return Err(RuleError::invalid("The Google recaptcha must be completed"));
        };

        let response = client::post(RECAPTCHA_URL)
            .form([
                ("secret", secret),
                ("response", token.to_owned()),
                ("remoteip", self.0.to_string()),
            ])
            .timeout(10.seconds())
            .retry(3, 200.milliseconds())
            .await;

        match response {
            Ok(response)
                if response
                    .json::<Verification>()
                    .is_ok_and(|verification| verification.success) =>
            {
                Ok(())
            }
            Err(Error::Connection(_)) => Err(RuleError::invalid(
                "The Google recaptcha could not be verified. Please try again.",
            )),
            _ => Err(RuleError::invalid("The Google recaptcha was not successful.")),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

pub struct Turnstile(pub IpAddr);

impl ValidationRule for Turnstile {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let settings = Settings::load().await?;
        let Some(secret) = turnstile_secret(&settings) else {
            return skip_unconfigured(&settings, "cloudflare_turnstile_enabled");
        };
        let Some(token) = filled(field).filter(|token| token.len() <= TURNSTILE_MAX_TOKEN_LENGTH) else {
            return Err(RuleError::invalid("Please verify that you are not a robot."));
        };

        let response = client::post(TURNSTILE_URL)
            .header("accept", "application/json")
            .form([
                ("secret", secret),
                ("response", token.to_owned()),
                ("remoteip", self.0.to_string()),
            ])
            .retry(3, 100.milliseconds())
            .await;
        let verification = match response {
            Ok(response) => response.json::<Verification>().ok(),
            Err(_) => None,
        };

        match verification {
            Some(verification) if verification.success => Ok(()),
            Some(verification) => Err(RuleError::invalid(turnstile_message(
                verification.error_codes.first().map_or("unexpected", String::as_str),
            ))),
            None => Err(RuleError::invalid(turnstile_message("internal-error"))),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

fn filled<'a>(field: &Field<'a>) -> Option<&'a str> {
    field
        .value
        .and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty())
}

fn turnstile_message(code: &str) -> &'static str {
    match code {
        "missing-input-secret" => "The secret parameter was not passed.",
        "invalid-input-secret" => "The secret parameter was invalid or did not exist.",
        "missing-input-response" => "The response parameter was not passed.",
        "invalid-input-response" => "The response parameter is invalid or has expired.",
        "bad-request" => "The request was rejected because it was malformed.",
        "timeout-or-duplicate" => "The response parameter has already been validated before.",
        "internal-error" => "An internal error happened while validating the response.",
        _ => "An unexpected error occurred.",
    }
}

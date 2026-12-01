use laravel::http::client;
use laravel::time::ToSpan;
use laravel::validation::{Field, Message, RuleError, ValidationRule};
use serde::Deserialize;

use crate::config::captcha::Captcha;
use crate::models::{FilteredWord, Settings};

const RECAPTCHA_URL: &str = "https://www.google.com/recaptcha/api/siteverify";
const TURNSTILE_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

pub struct Recaptcha {
    enabled: bool,
    secret: String,
    ip: String,
}

impl Recaptcha {
    pub fn new(settings: &Settings, captcha: &Captcha, ip: impl Into<String>) -> Self {
        Self {
            enabled: is_on(settings.get("google_recaptcha_enabled")),
            secret: captcha.recaptcha_secret.clone().unwrap_or_default(),
            ip: ip.into(),
        }
    }
}

impl ValidationRule for Recaptcha {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if !self.enabled {
            return Ok(());
        }

        let Some(token) = token(field) else {
            return Err(field.reject("The Google recaptcha must be completed"));
        };

        let response = client::post(RECAPTCHA_URL)
            .form([
                ("secret", self.secret.as_str()),
                ("response", token),
                ("remoteip", self.ip.as_str()),
            ])
            .await;

        match response {
            Err(_) => Err(field.reject("The Google recaptcha could not be verified. Please try again.")),
            Ok(response) if response.successful() && verified(&response).success => Ok(()),
            Ok(_) => Err(field.reject("The Google recaptcha was not successful.")),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

pub struct Turnstile {
    enabled: bool,
    secret: Option<String>,
}

impl Turnstile {
    pub fn new(settings: &Settings, captcha: &Captcha) -> Self {
        Self {
            enabled: is_on(settings.get("cloudflare_turnstile_enabled")),
            secret: captcha
                .turnstile_secret
                .clone()
                .filter(|secret| !secret.trim().is_empty()),
        }
    }
}

impl ValidationRule for Turnstile {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if !self.enabled {
            return Ok(());
        }

        // An enabled toggle without a secret would lock everyone out of the form...
        let Some(secret) = &self.secret else {
            tracing::warn!(
                "Cloudflare Turnstile is enabled in website_settings but TURNSTILE_SECRET_KEY is not configured; skipping captcha verification."
            );

            return Ok(());
        };

        let Some(token) = token(field) else {
            return Err(field.reject("Please verify that you are not a robot."));
        };

        let response = client::post(TURNSTILE_URL)
            .header("accept", "application/json")
            .form([("secret", secret.as_str()), ("response", token)])
            .retry(3, 100.milliseconds())
            .await;

        let result = match response {
            Ok(response) if response.status() == 200 => verified(&response),
            _ => Verification::failed("internal-error"),
        };

        if result.success {
            return Ok(());
        }

        let code = result.error_codes.first().map(String::as_str).unwrap_or_default();

        Err(field.reject(turnstile_message(code)))
    }

    fn implicit(&self) -> bool {
        true
    }
}

#[derive(Default, Deserialize)]
struct Verification {
    #[serde(default)]
    success: bool,
    #[serde(default, rename = "error-codes")]
    error_codes: Vec<String>,
}

impl Verification {
    fn failed(code: &str) -> Self {
        Self {
            success: false,
            error_codes: vec![code.to_owned()],
        }
    }
}

fn verified(response: &client::Response) -> Verification {
    response.json().unwrap_or_default()
}

fn token<'a>(field: &'a Field<'_>) -> Option<&'a str> {
    field
        .value
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|token| !token.is_empty())
}

fn is_on(value: Option<&str>) -> bool {
    value.and_then(|value| value.trim().parse::<i64>().ok()).unwrap_or(0) != 0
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

pub struct Wordfilter;

impl ValidationRule for Wordfilter {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        let settings = Settings::load().await?;

        if !settings.is_enabled("website_wordfilter_enabled") {
            return Ok(());
        }

        let value = value.to_ascii_lowercase();
        let words = FilteredWord::query().pluck(FilteredWord::word).await?;

        if words
            .iter()
            .any(|word| !word.is_empty() && value.contains(word.as_str()))
        {
            return Err(field.reject(
                Message::new("You entered something that is not allowed on :hotel")
                    .with("hotel", settings.get("hotel_name").unwrap_or_default()),
            ));
        }

        Ok(())
    }
}

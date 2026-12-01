use laravel::db::{self, col};
use laravel::validation::{Field, RuleError, ValidationRule};
use regex::Regex;

use crate::actions::passwords;
use crate::models::{Settings, User};
use crate::support::php_values;

const DEFAULT_USERNAME_PATTERN: &str = "/^[a-zA-Z0-9_.-]+$/";

/// The username pattern from the `username_regex` setting, written as a PHP regex.
pub struct UsernameFormat;

impl ValidationRule for UsernameFormat {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|value| value.as_str()) else {
            return Err(field.reject("The :attribute field format is invalid."));
        };
        let settings = Settings::load().await?;
        let pattern = php_values::or(settings.get("username_regex"), DEFAULT_USERNAME_PATTERN);

        if php_regex(pattern)?.is_match(value) {
            Ok(())
        } else {
            Err(field.reject("The :attribute field format is invalid."))
        }
    }
}

pub struct Wordfilter;

impl ValidationRule for Wordfilter {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let settings = Settings::load().await?;
        if settings.get("website_wordfilter_enabled") != Some("1") {
            return Ok(());
        }

        let value = field
            .value
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let words: Vec<String> = db::table("website_wordfilter").pluck("word").await?;
        let blocked = words
            .iter()
            .any(|word| !word.is_empty() && value.contains(word.as_str()));

        if blocked {
            let hotel = settings.get("hotel_name").unwrap_or_default();

            return Err(RuleError::invalid(format!(
                "You entered something that is not allowed on {hotel}"
            )));
        }

        Ok(())
    }
}

pub struct BetaCode;

impl ValidationRule for BetaCode {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let settings = Settings::load().await?;
        if !matches!(settings.get("requires_beta_code"), Some(value) if !value.is_empty() && value != "0") {
            return Ok(());
        }

        let code = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        let unused = db::table("website_beta_codes")
            .filter(col("code").eq(code) & col("user_id").is_null())
            .exists()
            .await?;

        if unused {
            Ok(())
        } else {
            Err(RuleError::invalid("The beta code is invalid."))
        }
    }
}

/// Checks the logged-in player's password, argon2, bcrypt or plain text. It never rehashes,
/// because a new hash would log the player out of the session they are using.
pub struct CurrentPassword(pub User);

impl ValidationRule for CurrentPassword {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let password = field.value.and_then(|value| value.as_str()).unwrap_or_default();

        if passwords::matches(self.0.password.as_str(), password).await {
            Ok(())
        } else {
            Err(field.reject("It seems like your current password is wrong."))
        }
    }
}

/// Turns a PHP pattern such as `/^[a-z]+$/iu` into a Rust regex.
fn php_regex(pattern: &str) -> laravel::Result<Regex> {
    let invalid = || laravel::Error::msg(format!("The username regex `{pattern}` is not a valid pattern."));

    let opening = pattern.chars().next().ok_or_else(invalid)?;
    let closing = match opening {
        '(' => ')',
        '{' => '}',
        '[' => ']',
        '<' => '>',
        other => other,
    };
    let end = pattern.rfind(closing).filter(|end| *end > 0).ok_or_else(invalid)?;
    let body = &pattern[opening.len_utf8()..end];
    let flags: String = pattern[end + closing.len_utf8()..]
        .chars()
        .filter(|flag| matches!(flag, 'i' | 'm' | 's' | 'x'))
        .collect();
    let pattern = if flags.is_empty() {
        body.to_owned()
    } else {
        format!("(?{flags}){body}")
    };

    Regex::new(&pattern).map_err(|_| invalid())
}

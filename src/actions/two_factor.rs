use constant_time_eq::constant_time_eq;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::{cache, db, str};
use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
use serde::Serialize;
use totp_rs::{Algorithm, Builder, Secret};

use crate::models::User;
use crate::support::php_crypt;

const STEP_SECONDS: u64 = 30;
const ACCEPTED_STEPS_AROUND_NOW: u64 = 1;
const SECRET_BYTES: usize = 10;
const RECOVERY_CODES: usize = 8;
const QR_CODE_SIZE: u32 = 192;

#[derive(Serialize)]
pub struct Setup {
    enabled: bool,
    qr_code: Option<String>,
    recovery_codes: Vec<String>,
}

pub fn setup(user: &User) -> laravel::Result<Setup> {
    let enabled = user.has_two_factor();
    let qr_code = match &user.two_factor_secret {
        Some(secret) if !enabled => Some(qr_code_svg(&qr_code_url(
            &laravel::config().app.name,
            &user.username,
            &php_crypt::decrypt(secret)?,
        ))?),
        _ => None,
    };
    let recovery_codes = match &user.two_factor_recovery_codes {
        Some(codes) => serde_json::from_str(&php_crypt::decrypt(codes)?)?,
        None => Vec::new(),
    };

    Ok(Setup {
        enabled,
        qr_code,
        recovery_codes,
    })
}

/// Stores a new secret and recovery codes unless the player already has a secret, as Fortify does.
pub async fn enable(user: &mut User) -> laravel::Result<()> {
    if user.two_factor_secret.is_some() {
        return Ok(());
    }

    let secret = Secret::new(Box::new(rand::random::<[u8; SECRET_BYTES]>())).to_base32();
    let codes: Vec<String> = (0..RECOVERY_CODES).map(|_| new_recovery_code()).collect();

    update!(user {
        two_factor_secret: Some(php_crypt::encrypt(&secret)?),
        two_factor_recovery_codes: Some(php_crypt::encrypt(&serde_json::to_string(&codes)?)?),
    })
    .await
}

pub async fn confirm(user: &mut User, code: &str) -> laravel::Result<bool> {
    if code.is_empty() || !accepts_code(user, code).await? {
        return Ok(false);
    }

    update!(user {
        two_factor_confirmed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(true)
}

pub async fn disable(user: &mut User) -> laravel::Result<()> {
    update!(user {
        two_factor_secret: None::<String>,
        two_factor_recovery_codes: None::<String>,
        two_factor_confirmed_at: None::<Timestamp>,
    })
    .await
}

/// The `otpauth://` link Google2FA puts in the QR code.
pub fn qr_code_url(company: &str, holder: &str, secret: &str) -> String {
    format!(
        "otpauth://totp/{company}:{holder}?secret={secret}&issuer={company}&algorithm=SHA1&digits=6&period=30",
        company = raw_url_encode(company),
        holder = raw_url_encode(holder),
    )
}

fn qr_code_svg(content: &str) -> laravel::Result<String> {
    let code = QrCode::with_error_correction_level(content, EcLevel::L)
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let image = code
        .render::<svg::Color>()
        .min_dimensions(QR_CODE_SIZE, QR_CODE_SIZE)
        .quiet_zone(false)
        .dark_color(svg::Color("#2d3748"))
        .light_color(svg::Color("#ffffff"))
        .build();

    Ok(image
        .strip_prefix(r#"<?xml version="1.0" standalone="yes"?>"#)
        .unwrap_or(&image)
        .trim()
        .to_owned())
}

fn raw_url_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn new_recovery_code() -> String {
    format!("{}-{}", str::random(10), str::random(10))
}

pub async fn accepts_code(user: &User, code: &str) -> laravel::Result<bool> {
    let Some(secret) = &user.two_factor_secret else {
        return Ok(false);
    };
    let Some(step) = matching_step(&php_crypt::decrypt(secret)?, code)? else {
        return Ok(false);
    };

    let is_first_use = cache::add(&format!("two-factor-code:{}:{step}", user.id), true, 2.minutes()).await?;

    Ok(is_first_use)
}

pub async fn redeem_recovery_code(user: &User, recovery_code: &str) -> laravel::Result<bool> {
    let user_id = user.id;

    db::transaction(async |_| {
        let Some(mut user) = User::query()
            .filter(User::id.eq(user_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };
        let Some(stored) = &user.two_factor_recovery_codes else {
            return Ok(false);
        };

        let mut codes: Vec<String> = serde_json::from_str(&php_crypt::decrypt(stored)?)?;
        let Some(used) = codes
            .iter_mut()
            .find(|code| constant_time_eq(code.as_bytes(), recovery_code.as_bytes()))
        else {
            return Ok(false);
        };
        *used = new_recovery_code();

        let two_factor_recovery_codes = php_crypt::encrypt(&serde_json::to_string(&codes)?)?;
        update!(user {
            two_factor_recovery_codes: Some(two_factor_recovery_codes)
        })
        .await?;

        Ok(true)
    })
    .await
}

fn matching_step(secret: &str, code: &str) -> laravel::Result<Option<u64>> {
    let Ok(secret) = Secret::try_from_base32(secret) else {
        return Ok(None);
    };
    let totp = Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_skew(0)
        .with_step_duration(STEP_SECONDS)
        .with_secret(secret)
        .build_noncompliant();
    let current_step = u64::try_from(laravel::now().timestamp().as_second()).unwrap_or_default() / STEP_SECONDS;

    let steps = current_step.saturating_sub(ACCEPTED_STEPS_AROUND_NOW)..=current_step + ACCEPTED_STEPS_AROUND_NOW;

    Ok(steps
        .into_iter()
        .find(|step| totp.check(code, step * STEP_SECONDS).is_some()))
}

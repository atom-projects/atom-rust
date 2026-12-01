use constant_time_eq::constant_time_eq;
use laravel::model::update;
use laravel::prelude::*;
use laravel::{cache, db, str};
use totp_rs::{Algorithm, Builder, Secret};

use crate::models::User;
use crate::support::php_crypt;

const STEP_SECONDS: u64 = 30;
const ACCEPTED_STEPS_AROUND_NOW: u64 = 1;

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
        *used = format!("{}-{}", str::random(10), str::random(10));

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

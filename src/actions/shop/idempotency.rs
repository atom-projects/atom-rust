use constant_time_eq::constant_time_eq;
use laravel::errors::Status;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use laravel::{db, str};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::models::{ApiIdempotencyKey, User};

const KEY_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    PackagePurchase,
    PaypalOrder,
}

impl Operation {
    fn name(self) -> &'static str {
        match self {
            Self::PackagePurchase => "package-purchase",
            Self::PaypalOrder => "paypal-order",
        }
    }
}

#[derive(Debug, thiserror::Error, Status)]
pub enum IdempotencyConflict {
    #[error("This idempotency key was already used with different input.")]
    #[status(409)]
    DifferentInput,
    #[error("This unresolved PayPal order needs reconciliation before it can be retried.")]
    #[status(409)]
    Unresolved,
}

// The key row is created outside the transaction, so a retry of an interrupted attempt reuses its provider reference...
pub async fn run<F>(
    user: &User,
    operation: Operation,
    key: Option<&str>,
    input: &impl Serialize,
    perform: F,
) -> laravel::Result<Value>
where
    F: AsyncFnOnce(String) -> laravel::Result<Value>,
{
    let key = validated(key)?;
    let request_hash = sha256(&serde_json::to_string(input)?);

    let record = ApiIdempotencyKey::first_or_create(
        ApiIdempotencyKey::user_id.eq(user.id)
            & ApiIdempotencyKey::operation.eq(operation.name())
            & ApiIdempotencyKey::key_hash.eq(sha256(key)),
        create!(ApiIdempotencyKey {
            request_hash: &request_hash,
            operation_reference: str::uuid().to_string(),
            ..
        }),
    )
    .await?;

    db::transaction(async |_| {
        let mut locked = ApiIdempotencyKey::query()
            .filter(ApiIdempotencyKey::id.eq(record.id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if !constant_time_eq(locked.request_hash.as_bytes(), request_hash.as_bytes()) {
            return Err(IdempotencyConflict::DifferentInput.into());
        }
        if let Some(response) = &locked.response {
            return Ok(response.clone());
        }
        if operation == Operation::PaypalOrder && is_past_retry_window(&locked) {
            return Err(IdempotencyConflict::Unresolved.into());
        }

        let response = perform(format!("atom-order-{}", locked.operation_reference)).await?;

        update!(locked {
            response: Some(response.clone()),
            expires_at: laravel::now().plus(30.days()).timestamp(),
        })
        .await?;

        Ok(response)
    })
    .await
}

pub async fn prune() -> laravel::Result<()> {
    ApiIdempotencyKey::query()
        .filter(
            ApiIdempotencyKey::response.is_not_null() & ApiIdempotencyKey::expires_at.le(laravel::now().timestamp()),
        )
        .delete()
        .await?;

    Ok(())
}

fn validated(key: Option<&str>) -> laravel::Result<&str> {
    let Some(key) = key.filter(|key| !key.trim().is_empty()) else {
        invalid!(idempotency_key => "The idempotency key field is required.");
    };

    if key.chars().count() > KEY_LIMIT {
        invalid!(idempotency_key => "The idempotency key field must not be greater than 100 characters.");
    }
    if !key
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-'))
    {
        invalid!(idempotency_key => "The idempotency key field format is invalid.");
    }

    Ok(key)
}

fn is_past_retry_window(record: &ApiIdempotencyKey) -> bool {
    let window_start = laravel::now().minus(6.hours()).timestamp();

    record.created_at.is_none_or(|created_at| created_at <= window_start)
}

fn sha256(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

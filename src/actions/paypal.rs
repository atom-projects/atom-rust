use laravel::db;
use laravel::http::client::reqwest::Url;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::handlers::{paypal_cancellations, paypal_returns};
use crate::models::{PaypalTransaction, PaypalTransactionStatus, Settings, User};
use crate::services::paypal::{PaymentError, PaypalClient};
use crate::support::money::Currency;

const LARGEST_TOP_UP: i64 = 250;

#[derive(Serialize)]
pub struct Order {
    pub id: String,
    pub approval_url: String,
    pub amount_minor: i64,
    pub currency: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureOutcome {
    Missing,
    Credited,
    Mismatch,
}

enum Inspection {
    Credited,
    Approved,
    Pending,
}

struct Capture {
    id: String,
    amount: i64,
    currency: &'static str,
}

pub async fn create_order(user: &User, major_amount: i64, reference: Option<&str>) -> laravel::Result<Order> {
    let currency = Currency::storefront()?;
    let amount = currency
        .minor_from_major(major_amount)
        .ok_or(PaymentError::InvalidResponse)?;
    let order = order_request(currency, amount, reference).await?;

    let client = PaypalClient::connect().await?;
    let response = client.create_order(&order, reference).await?;

    let id = response["id"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 255)
        .ok_or(PaymentError::InvalidResponse)?;
    let approval_url = approval_url(&response["links"]).ok_or(PaymentError::InvalidResponse)?;

    PaypalTransaction::first_or_create(
        PaypalTransaction::user_id.eq(user.id) & PaypalTransaction::transaction_id.eq(id),
        create!(PaypalTransaction {
            status: PaypalTransactionStatus::Created,
            amount: amount.unsigned_abs(),
            currency: currency.code(),
            ..
        }),
    )
    .await?;

    Ok(Order {
        id: id.to_owned(),
        approval_url,
        amount_minor: amount,
        currency: currency.code(),
    })
}

pub async fn capture(transaction: &PaypalTransaction) -> laravel::Result<bool> {
    if transaction.credited_at.is_some() {
        return Ok(true);
    }

    let client = PaypalClient::connect().await?;

    capture_with(&client, transaction).await
}

pub async fn reconcile(transaction: &PaypalTransaction) -> laravel::Result<bool> {
    if transaction.credited_at.is_some() {
        return Ok(true);
    }

    let client = PaypalClient::connect().await?;

    match inspect(&client, &transaction.transaction_id).await? {
        Inspection::Credited => Ok(true),
        Inspection::Pending => Ok(false),
        Inspection::Approved => {
            let Some(transaction) =
                PaypalTransaction::first_where(PaypalTransaction::transaction_id.eq(&transaction.transaction_id))
                    .await?
            else {
                return Ok(false);
            };

            if transaction.credited_at.is_some() {
                return Ok(true);
            }

            capture_with(&client, &transaction).await
        }
    }
}

pub async fn cancel(transaction: &PaypalTransaction) -> laravel::Result<()> {
    db::transaction(async |_| {
        let locked = PaypalTransaction::query()
            .filter(PaypalTransaction::id.eq(transaction.id))
            .lock_for_update()
            .first()
            .await?;

        if let Some(mut locked) = locked.filter(|locked| locked.credited_at.is_none()) {
            update!(locked {
                status: Some(PaypalTransactionStatus::Cancelled),
                description: Some("The user cancelled the transaction.".to_owned()),
            })
            .await?;
        }

        Ok(())
    })
    .await
}

pub async fn apply_completed_capture(order_id: &str, payload: &Value) -> laravel::Result<bool> {
    let capture = parse_capture(payload)?;

    let outcome = match db::transaction(async |_| credit_locked_transaction(order_id, &capture).await).await {
        Err(error) if db::is_unique_violation(&error) => {
            hold_for_review(order_id, "Capture ID was already assigned to another order.").await?;

            CaptureOutcome::Mismatch
        }
        outcome => outcome?,
    };

    if outcome == CaptureOutcome::Mismatch {
        tracing::error!(order_id, capture_id = %capture.id, "PayPal capture requires manual review.");
    }

    Ok(outcome == CaptureOutcome::Credited)
}

async fn capture_with(client: &PaypalClient, transaction: &PaypalTransaction) -> laravel::Result<bool> {
    let transaction = prepare_legacy_transaction(client, transaction).await?;
    let order_id = &transaction.transaction_id;

    let response = client
        .capture_order(order_id, &format!("atom-capture-{order_id}"))
        .await?;
    if apply_order_response(order_id, &response).await? {
        return Ok(true);
    }

    Ok(matches!(inspect(client, order_id).await?, Inspection::Credited))
}

async fn inspect(client: &PaypalClient, order_id: &str) -> laravel::Result<Inspection> {
    let response = client.show_order(order_id).await?;

    if apply_order_response(order_id, &response).await? {
        return Ok(Inspection::Credited);
    }

    let status = match response["status"].as_str() {
        Some("APPROVED") => return Ok(Inspection::Approved),
        Some("CANCELLED") => PaypalTransactionStatus::Cancelled,
        Some("VOIDED") => PaypalTransactionStatus::Voided,
        _ => return Ok(Inspection::Pending),
    };

    update!(PaypalTransaction::query().filter(
        PaypalTransaction::transaction_id.eq(order_id) & PaypalTransaction::credited_at.is_null()
    ) {
        status: Some(status),
    })
    .await?;

    Ok(Inspection::Pending)
}

async fn apply_order_response(order_id: &str, response: &Value) -> laravel::Result<bool> {
    if !response["id"].is_null() && response["id"].as_str() != Some(order_id) {
        return Err(PaymentError::InvalidResponse.into());
    }

    let Some(captures) = response["purchase_units"][0]["payments"]["captures"].as_array() else {
        return Ok(false);
    };

    match captures.iter().find(|capture| capture["status"] == "COMPLETED") {
        Some(capture) => apply_completed_capture(order_id, capture).await,
        None => Ok(false),
    }
}

async fn credit_locked_transaction(order_id: &str, capture: &Capture) -> laravel::Result<CaptureOutcome> {
    let Some(mut transaction) = PaypalTransaction::query()
        .filter(PaypalTransaction::transaction_id.eq(order_id))
        .lock_for_update()
        .first()
        .await?
    else {
        return Ok(CaptureOutcome::Missing);
    };

    if transaction.credited_at.is_some() {
        return Ok(CaptureOutcome::Credited);
    }

    if i64::try_from(transaction.amount).ok() != Some(capture.amount) || transaction.currency != capture.currency {
        return review(&mut transaction, "Captured amount or currency did not match the order.").await;
    }

    let capture_used = PaypalTransaction::query()
        .filter(PaypalTransaction::capture_id.eq(&capture.id) & PaypalTransaction::id.ne(transaction.id))
        .exists()
        .await?;
    if capture_used {
        return review(&mut transaction, "Capture ID was already assigned to another order.").await;
    }

    let Some(mut owner) = User::query()
        .filter(User::id.eq(transaction.user_id))
        .lock_for_update()
        .first()
        .await?
    else {
        return review(&mut transaction, "The transaction owner no longer exists.").await;
    };

    update!(owner { website_balance += transaction.amount }).await?;
    update!(transaction {
        capture_id: Some(capture.id.clone()),
        status: Some(PaypalTransactionStatus::Completed),
        description: None,
        credited_at: laravel::now(),
    })
    .await?;

    Ok(CaptureOutcome::Credited)
}

async fn review(transaction: &mut PaypalTransaction, reason: &str) -> laravel::Result<CaptureOutcome> {
    update!(transaction {
        status: Some(PaypalTransactionStatus::Review),
        description: Some(reason.to_owned()),
    })
    .await?;

    Ok(CaptureOutcome::Mismatch)
}

async fn hold_for_review(order_id: &str, reason: &str) -> laravel::Result<()> {
    update!(PaypalTransaction::query().filter(
        PaypalTransaction::transaction_id.eq(order_id) & PaypalTransaction::credited_at.is_null()
    ) {
        status: Some(PaypalTransactionStatus::Review),
        description: Some(reason.to_owned()),
    })
    .await?;

    Ok(())
}

// Orders created before amounts were stored in minor units only learn their amount from PayPal...
async fn prepare_legacy_transaction(
    client: &PaypalClient,
    transaction: &PaypalTransaction,
) -> laravel::Result<PaypalTransaction> {
    if transaction.status != Some(PaypalTransactionStatus::LegacyCreated) {
        return Ok(transaction.clone());
    }

    let response = client.show_order(&transaction.transaction_id).await?;
    if response["id"].as_str() != Some(transaction.transaction_id.as_str()) {
        return Err(PaymentError::InvalidResponse.into());
    }

    let amount = &response["purchase_units"][0]["amount"];
    let (Some(value), Some(code)) = (amount["value"].as_str(), amount["currency_code"].as_str()) else {
        return Err(PaymentError::InvalidResponse.into());
    };
    let currency = Currency::of(code).map_err(|_| PaymentError::InvalidResponse)?;
    let minor = currency
        .minor_from_decimal(value)
        .ok_or(PaymentError::InvalidResponse)?;

    let storefront = Currency::storefront()?;
    let maximum = storefront.minor_from_major(LARGEST_TOP_UP).unwrap_or(i64::MAX);
    if currency != storefront || minor < 1 || minor > maximum {
        return Err(PaymentError::CaptureMismatch.into());
    }

    update!(PaypalTransaction::query().filter(
        PaypalTransaction::id.eq(transaction.id)
            & PaypalTransaction::status.eq(PaypalTransactionStatus::LegacyCreated)
            & PaypalTransaction::amount.eq(0_u64)
    ) {
        status: Some(PaypalTransactionStatus::Created),
        amount: minor.unsigned_abs(),
        currency: currency.code(),
    })
    .await?;

    PaypalTransaction::find_or_fail(transaction.id).await
}

fn parse_capture(payload: &Value) -> Result<Capture, PaymentError> {
    let id = payload["id"].as_str().filter(|id| !id.is_empty() && id.len() <= 255);
    let value = payload["amount"]["value"].as_str();
    let code = payload["amount"]["currency_code"].as_str();

    let (Some(id), Some(value), Some(code), "COMPLETED") = (id, value, code, payload["status"].as_str().unwrap_or(""))
    else {
        return Err(PaymentError::InvalidCapture);
    };
    let currency = Currency::of(code).map_err(|_| PaymentError::InvalidCapture)?;
    let amount = currency.minor_from_decimal(value).ok_or(PaymentError::InvalidCapture)?;

    Ok(Capture {
        id: id.to_owned(),
        amount,
        currency: currency.code(),
    })
}

async fn order_request(currency: Currency, amount: i64, reference: Option<&str>) -> laravel::Result<Value> {
    let settings = Settings::load().await?;
    let mut purchase_unit = json!({
        "amount": { "currency_code": currency.code(), "value": currency.decimal(amount) },
    });

    if let Some(reference) = reference {
        purchase_unit["custom_id"] = json!(reference);
    }

    Ok(json!({
        "intent": "CAPTURE",
        "application_context": {
            "return_url": route!(paypal_returns::show)?,
            "cancel_url": route!(paypal_cancellations::show)?,
            "brand_name": settings.get("hotel_name"),
            "landing_page": "BILLING",
            "shipping_preference": "NO_SHIPPING",
            "user_action": "PAY_NOW",
        },
        "purchase_units": [purchase_unit],
    }))
}

fn approval_url(links: &Value) -> Option<String> {
    links.as_array()?.iter().find_map(|link| {
        let href = link["href"].as_str().filter(|_| link["rel"] == "approve")?;
        let url = Url::parse(href).ok()?;
        let host = url.host_str()?.to_lowercase();

        (url.scheme() == "https" && (host == "paypal.com" || host.ends_with(".paypal.com"))).then(|| href.to_owned())
    })
}

pub struct Reconciliation {
    pub inspected: usize,
    pub failed: usize,
}

pub async fn reconcile_pending(limit: u64) -> laravel::Result<Reconciliation> {
    let transactions = PaypalTransaction::query()
        .filter(
            PaypalTransaction::credited_at.is_null()
                & PaypalTransaction::status
                    .is_not_in([PaypalTransactionStatus::Cancelled, PaypalTransactionStatus::Review])
                & PaypalTransaction::created_at.ge(laravel::now().minus(30.days()).timestamp()),
        )
        .order_by(PaypalTransaction::last_reconciled_at)
        .order_by(PaypalTransaction::created_at)
        .limit(limit)
        .get()
        .await?;
    let mut failed = 0;

    for transaction in &transactions {
        if let Err(error) = reconcile(transaction).await {
            failed += 1;

            tracing::warn!(order_id = %transaction.transaction_id, %error, "PayPal order reconciliation failed.");
        }

        update!(PaypalTransaction::query().filter(PaypalTransaction::id.eq(transaction.id)) {
            last_reconciled_at: laravel::now(),
        })
        .await?;
    }

    Ok(Reconciliation {
        inspected: transactions.len(),
        failed,
    })
}

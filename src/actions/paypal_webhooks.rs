use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::paypal;
use crate::config::paypal::Paypal;
use crate::models::PaypalTransaction;
use crate::services::paypal::{PaymentError, PaypalClient};

const CAPTURE_COMPLETED: &str = "PAYMENT.CAPTURE.COMPLETED";
const ORDER_APPROVED: &str = "CHECKOUT.ORDER.APPROVED";

const TRANSMISSION_HEADERS: [(&str, &str); 5] = [
    ("auth_algo", "paypal-auth-algo"),
    ("cert_url", "paypal-cert-url"),
    ("transmission_id", "paypal-transmission-id"),
    ("transmission_sig", "paypal-transmission-sig"),
    ("transmission_time", "paypal-transmission-time"),
];

pub fn webhook_id() -> Option<String> {
    laravel::config()
        .section::<Paypal>()
        .webhook_id
        .clone()
        .filter(|id| !id.trim().is_empty())
}

pub async fn verify(request: &Request, webhook_id: &str, event: &Value) -> Result<bool, PaymentError> {
    let client = PaypalClient::connect().await?;

    let mut verification = json!({});
    for (field, header) in TRANSMISSION_HEADERS {
        let Some(value) = request.header(header) else {
            return Ok(false);
        };
        verification[field] = json!(value);
    }
    verification["webhook_id"] = json!(webhook_id);
    verification["webhook_event"] = event.clone();

    Ok(client.verify_webhook_signature(&verification).await)
}

pub async fn handle(event: &Value) -> laravel::Result<()> {
    let resource = &event["resource"];
    let Some(event_type) = event["event_type"].as_str() else {
        return Err(PaymentError::InvalidResponse.into());
    };
    if !resource.is_object() && !resource.is_array() {
        return Err(PaymentError::InvalidResponse.into());
    }

    match event_type {
        ORDER_APPROVED => capture_approved_order(&resource["id"]).await,
        CAPTURE_COMPLETED => match non_empty(&resource["supplementary_data"]["related_ids"]["order_id"]) {
            Some(order_id) => paypal::apply_completed_capture(order_id, resource).await.map(drop),
            None => Ok(()),
        },
        _ => Ok(()),
    }
}

async fn capture_approved_order(order_id: &Value) -> laravel::Result<()> {
    let Some(order_id) = non_empty(order_id) else {
        return Ok(());
    };
    let Some(transaction) = PaypalTransaction::first_where(PaypalTransaction::transaction_id.eq(order_id)).await?
    else {
        return Ok(());
    };

    match paypal::capture(&transaction).await {
        Err(error) if !error.is::<PaymentError>() => Err(PaymentError::Gateway(error.to_string()).into()),
        result => result.map(drop),
    }
}

fn non_empty(value: &Value) -> Option<&str> {
    value.as_str().filter(|value| !value.is_empty())
}

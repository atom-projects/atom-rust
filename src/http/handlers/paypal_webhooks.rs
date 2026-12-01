use laravel::http::IntoResponse;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::paypal_webhooks;
use crate::services::paypal::PaymentError;

pub async fn store(request: Request) -> laravel::Result<Response> {
    let Some(webhook_id) = paypal_webhooks::webhook_id() else {
        tracing::error!("PayPal webhook received without PAYPAL_WEBHOOK_ID configuration.");

        return Ok(message(StatusCode::SERVICE_UNAVAILABLE, "Webhook is not configured."));
    };

    let event = request
        .content()
        .and_then(|body| serde_json::from_slice::<Value>(body).ok())
        .unwrap_or(Value::Null);

    match paypal_webhooks::verify(&request, &webhook_id, &event).await {
        Ok(true) => {}
        Ok(false) => return Ok(message(StatusCode::BAD_REQUEST, "Invalid webhook signature.")),
        Err(error) => {
            tracing::warn!(%error, "PayPal webhook verification could not be completed.");

            return Ok(message(StatusCode::SERVICE_UNAVAILABLE, "Verification unavailable."));
        }
    }

    match paypal_webhooks::handle(&event).await {
        Ok(()) => Ok(Json(json!([])).into_response()),
        Err(error) if error.is::<PaymentError>() => {
            tracing::warn!(
                event_id = event["id"].as_str(),
                event_type = event["event_type"].as_str(),
                %error,
                "Verified PayPal webhook processing failed.",
            );

            Ok(message(StatusCode::SERVICE_UNAVAILABLE, "Webhook processing failed."))
        }
        Err(error) => Err(error),
    }
}

fn message(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "message": message }))).into_response()
}

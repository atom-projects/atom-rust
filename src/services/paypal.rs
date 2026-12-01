use laravel::errors::Status;
use laravel::http::client;
use serde_json::{Value, json};

use crate::config::paypal::Paypal;

#[derive(Debug, thiserror::Error, Status)]
pub enum PaymentError {
    #[status(503)]
    #[error("PayPal could not process the request: {0}")]
    Gateway(String),
    #[status(503)]
    #[error("PayPal returned an invalid payment response.")]
    InvalidResponse,
    #[status(503)]
    #[error("The PayPal capture did not match the expected payment.")]
    CaptureMismatch,
    #[status(503)]
    #[error("PayPal capture data is incomplete or invalid.")]
    InvalidCapture,
}

impl Paypal {
    fn api_url(&self) -> &'static str {
        if self.mode == "sandbox" {
            "https://api-m.sandbox.paypal.com"
        } else {
            "https://api-m.paypal.com"
        }
    }

    fn credentials(&self) -> Option<(&str, &str)> {
        if !self.is_configured() {
            return None;
        }

        let (client_id, client_secret) = if self.mode == "sandbox" {
            (&self.sandbox_client_id, &self.sandbox_client_secret)
        } else {
            (&self.live_client_id, &self.live_client_secret)
        };

        Some((client_id.as_deref()?, client_secret.as_deref()?))
    }
}

pub struct PaypalClient {
    api_url: &'static str,
    token: String,
}

impl PaypalClient {
    pub async fn connect() -> Result<Self, PaymentError> {
        let config = laravel::config();
        let config = config.section::<Paypal>();
        let Some((client_id, client_secret)) = config.credentials() else {
            return Err(PaymentError::Gateway("PayPal credentials are not configured".into()));
        };

        let response = client::post(format!("{}/v1/oauth2/token", config.api_url()))
            .basic_auth(client_id, client_secret)
            .accept_json()
            .form([("grant_type", "client_credentials")])
            .await
            .map_err(gateway)?;
        let token = response
            .json::<Value>()
            .ok()
            .filter(|_| response.successful())
            .and_then(|body| body["access_token"].as_str().map(str::to_owned))
            .ok_or_else(|| PaymentError::Gateway("PayPal did not return an access token".into()))?;

        Ok(Self {
            api_url: config.api_url(),
            token,
        })
    }

    pub async fn create_order(&self, order: &Value, request_id: Option<&str>) -> Result<Value, PaymentError> {
        let mut request = client::post(format!("{}/v2/checkout/orders", self.api_url))
            .token(&self.token)
            .accept_json()
            .json(order);

        if let Some(request_id) = request_id {
            request = request.header("paypal-request-id", request_id);
        }

        respond(request.await)
    }

    pub async fn capture_order(&self, order_id: &str, request_id: &str) -> Result<Value, PaymentError> {
        let request = client::post(format!("{}/v2/checkout/orders/{{order}}/capture", self.api_url))
            .url_parameters([("order", order_id)])
            .token(&self.token)
            .accept_json()
            .header("paypal-request-id", request_id)
            .json(json!({}));

        respond(request.await)
    }

    pub async fn show_order(&self, order_id: &str) -> Result<Value, PaymentError> {
        let request = client::get(format!("{}/v2/checkout/orders/{{order}}", self.api_url))
            .url_parameters([("order", order_id)])
            .token(&self.token)
            .accept_json();

        respond(request.await)
    }

    // A failed verification request counts as unverified; PayPal retries the delivery later.
    pub async fn verify_webhook_signature(&self, verification: &Value) -> bool {
        let request = client::post(format!("{}/v1/notifications/verify-webhook-signature", self.api_url))
            .token(&self.token)
            .accept_json()
            .json(verification);

        match request.await {
            Ok(response) if response.successful() => response
                .json::<Value>()
                .is_ok_and(|body| body["verification_status"] == "SUCCESS"),
            Ok(response) => {
                tracing::warn!(status = %response.status(), "PayPal webhook verification request was rejected.");

                false
            }
            Err(error) => {
                tracing::warn!(%error, "PayPal webhook verification request failed.");

                false
            }
        }
    }
}

// PayPal's 4xx answers come back as an `error` document, as the PHP SDK returned them...
fn respond(response: Result<client::Response, client::Error>) -> Result<Value, PaymentError> {
    let response = response.map_err(gateway)?;
    let body = response.json::<Value>().unwrap_or(Value::Null);

    if response.client_error() {
        return Ok(json!({ "error": body }));
    }
    if !response.successful() || !body.is_object() {
        return Err(PaymentError::Gateway(format!(
            "PayPal answered with status {}",
            response.status()
        )));
    }

    Ok(body)
}

fn gateway(error: client::Error) -> PaymentError {
    PaymentError::Gateway(error.to_string())
}

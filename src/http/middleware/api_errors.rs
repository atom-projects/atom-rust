use http_body_util::BodyExt;
use laravel::http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

const API_PREFIX: &str = "/api/v1";
const SERVER_MESSAGE: &str = "The request could not be completed.";

#[middleware]
pub async fn api_error_codes(request: Request, next: Next) -> laravel::Result<Response> {
    let is_api = request.path().starts_with(API_PREFIX);
    let mut response = next.run(request).await;
    let status = response.status();

    if !is_api || status.as_u16() < 400 || !is_json(&response) {
        return Ok(response);
    }

    let body = std::mem::take(response.body_mut()).collect().await?.to_bytes();
    let coded = match serde_json::from_slice::<Value>(&body) {
        Ok(Value::Object(error)) => serde_json::to_vec(&with_code(status, error))?,
        _ => body.to_vec(),
    };

    response.headers_mut().remove(CONTENT_LENGTH);
    *response.body_mut() = coded.into();

    Ok(response)
}

fn is_json(response: &Response) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("application/json"))
}

fn with_code(status: StatusCode, mut error: Map<String, Value>) -> Map<String, Value> {
    if error.contains_key("code") {
        return error;
    }

    let message = match error.remove("message") {
        Some(Value::String(message)) if !status.is_server_error() => message,
        _ => SERVER_MESSAGE.to_owned(),
    };
    let mut coded = Map::new();
    coded.insert("code".to_owned(), json!(code(status)));
    coded.insert("message".to_owned(), json!(message));
    if let Some(errors) = error.remove("errors") {
        coded.insert("errors".to_owned(), errors);
    }

    coded
}

fn code(status: StatusCode) -> &'static str {
    match status.as_u16() {
        400 => "invalid_request",
        401 => "unauthenticated",
        403 => "forbidden",
        404 => "not_found",
        405 => "method_not_allowed",
        409 => "conflict",
        419 => "csrf_token_mismatch",
        422 => "validation_failed",
        423 => "password_confirmation_required",
        429 => "rate_limited",
        503 => "service_unavailable",
        _ => "server_error",
    }
}

use laravel::db::AfterCommitError;
use laravel::http::IntoResponse;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::currencies::CurrencyGrantRefused;
use crate::services::rcon::RconError;

/// Answers an emulator failure the way PHP does on `/api/v1`, and returns every other error.
pub fn rescue(error: laravel::Error) -> laravel::Result<Response> {
    if !is_emulator_failure(&error) {
        return Err(error);
    }

    laravel::report(error);

    Ok(unavailable())
}

fn unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({
            "code": "integration_unavailable",
            "message": "The integration could not complete this request.",
        })),
    )
        .into_response()
}

// Emulator commands are the only work these routes run after a commit...
fn is_emulator_failure(error: &laravel::Error) -> bool {
    error.is::<RconError>() || error.is::<CurrencyGrantRefused>() || error.is::<AfterCommitError>()
}

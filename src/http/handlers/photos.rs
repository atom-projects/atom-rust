use laravel::prelude::*;
use serde_json::json;

pub async fn index() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "code": "feature_unavailable",
            "message": "This feature is not available on this hotel.",
        })),
    )
        .into_response()
}

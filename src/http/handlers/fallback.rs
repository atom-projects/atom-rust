use laravel::prelude::*;
use serde_json::json;

pub async fn show(request: Request) -> laravel::Result<Response> {
    if !request.path().starts_with("/api/v1") {
        return Err(laravel::abort(404));
    }

    Ok((
        StatusCode::NOT_FOUND,
        Json(json!({ "code": "not_found", "message": "Not Found" })),
    )
        .into_response())
}

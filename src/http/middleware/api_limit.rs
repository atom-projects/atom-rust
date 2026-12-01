use laravel::auth::Auth;
use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::User;

#[middleware]
pub async fn api_throttle(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    if !request.path().starts_with("/api/v1") {
        return Ok(next.run(request).await);
    }

    let client = match auth.id().await? {
        Some(id) => id.to_string(),
        None => request.ip().to_string(),
    };

    Throttle::per_minute(60)
        .by(format!("api:{client}"))
        .handle(request, next)
        .await
}

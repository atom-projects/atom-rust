use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};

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
    let key = format!("api:{client}");
    let limit = Limit::per_minute(60);

    rate_limit::check(&key, limit).await??;
    rate_limit::hit(&key, limit).await?;

    Ok(next.run(request).await)
}

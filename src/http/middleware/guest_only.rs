use laravel::auth::Auth;
use laravel::config::Section;
use laravel::http::{IntoResponse, Next, middleware};
use laravel::prelude::*;
use serde_json::json;

use crate::config::account::Account;
use crate::models::User;

/// Lets only guests through, as PHP `RedirectIfAuthenticated`: JSON clients get an empty `200`.
#[middleware]
pub async fn guest(
    auth: Auth<User>,
    config: Section<Account>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !auth.check().await? {
        return Ok(next.run(request).await);
    }

    if request.expects_json() {
        return Ok(Json(json!([])).into_response());
    }

    Ok(Redirect::to(config.frontend_page("/me")).into_response())
}

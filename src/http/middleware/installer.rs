use constant_time_eq::constant_time_eq;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::actions::installation;

const SESSION_KEY: &str = "installer.code";

/// Lets a request through only while the hotel is not installed, the session holds the current setup code
/// and the request comes from the address that entered it.
#[middleware]
pub async fn installer_unlocked(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_unless(is_unlocked(&session, &request.ip().to_string()).await?, 403)?;

    Ok(next.run(request).await)
}

pub async fn is_unlocked(session: &Session, ip: &str) -> laravel::Result<bool> {
    if installation::is_complete().await? || installation::claimed_by_another(ip).await? {
        return Ok(false);
    }

    let Some(code) = session.get::<String>(SESSION_KEY) else {
        return Ok(false);
    };

    code_matches(&code).await
}

pub async fn code_matches(code: &str) -> laravel::Result<bool> {
    Ok(constant_time_eq(
        code.as_bytes(),
        installation::setup_code().await?.as_bytes(),
    ))
}

pub fn unlock(session: &Session, code: &str) {
    session.put(SESSION_KEY, code);
}

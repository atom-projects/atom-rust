use laravel::prelude::*;

/// The session key PHP Fortify keeps the last password confirmation under, as a Unix timestamp.
const CONFIRMED_AT: &str = "auth.password_confirmed_at";

pub fn confirm(session: &Session) {
    session.put(CONFIRMED_AT, now());
}

/// Seconds since the player last confirmed their password, counted from 1970 when they never did.
pub fn seconds_since(session: &Session) -> i64 {
    now() - session.get::<i64>(CONFIRMED_AT).unwrap_or(0)
}

fn now() -> i64 {
    laravel::now().timestamp().as_second()
}

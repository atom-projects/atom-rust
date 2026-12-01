use argon2::{Argon2, PasswordVerifier};
use constant_time_eq::constant_time_eq;
use laravel::db::{self, col, values};
use laravel::hash::{self, Password};
use laravel::model::update;
use laravel::str;

use crate::models::User;

const PLUS_TOKEN_TABLES: [&str; 3] = ["user_access_tokens", "user_remember_tokens", "user_sessions"];

pub async fn verify(user: &User, password: &Password) -> laravel::Result<bool> {
    if hash::check(password, &user.password).await {
        return Ok(true);
    }

    verify_legacy(user, password).await
}

/// Accepts the argon2 hashes PHP wrote and the plain text Plus once stored, then stores a bcrypt hash instead.
pub async fn verify_legacy(user: &User, password: &Password) -> laravel::Result<bool> {
    let stored = user.password.as_str();

    let matches = match stored {
        "" => false,
        _ if is_bcrypt(stored) => false,
        _ if stored.starts_with("$argon2") => argon2_matches(stored, password),
        _ => constant_time_eq(stored.as_bytes(), password.as_str().as_bytes()),
    };

    if matches {
        let mut user = user.clone();
        update!(user { password: password }).await?;
    }

    Ok(matches)
}

pub async fn reset(user: &User, password: &Password) -> laravel::Result<()> {
    let mut user = user.clone();
    update!(user { password: password }).await?;

    revoke_credentials(&user).await
}

/// Ends every login PHP and Plus issued under the old password, as PHP `changePassword` does.
pub async fn revoke_credentials(user: &User) -> laravel::Result<()> {
    let now = laravel::now().datetime();

    db::table("users")
        .filter(col("id").eq(user.id))
        .update(values! {
            website_remember_token: str::random(60),
            credential_generation: col("credential_generation") + 1,
            auth_ticket: None::<String>,
            auth_ticket_expires_at: None::<String>,
            auth_ticket_exchanged: false,
            auth_ticket_session: None::<String>,
        })
        .await?;

    for table in PLUS_TOKEN_TABLES {
        db::table(table)
            .filter(col("user_id").eq(user.id) & col("revoked_at").is_null())
            .update(values! { revoked_at: now })
            .await?;
    }

    Ok(())
}

fn is_bcrypt(stored: &str) -> bool {
    ["$2y$", "$2b$", "$2a$"].iter().any(|prefix| stored.starts_with(prefix))
}

fn argon2_matches(stored: &str, password: &Password) -> bool {
    argon2::PasswordHash::new(stored).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_str().as_bytes(), &parsed)
            .is_ok()
    })
}

use std::num::NonZeroUsize;
use std::sync::LazyLock;

use argon2::password_hash::SaltString;
use argon2::{Algorithm, Argon2, Params, PasswordHasher, PasswordVerifier, Version};
use constant_time_eq::constant_time_eq;
use laravel::db::{self, col, values};
use laravel::hash::{self, Password, PasswordHash};
use laravel::model::update;
use laravel::{str, task};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::models::User;

/// PHP Laravel's argon2id options, which the Plus driver hashes with.
const MEMORY_KIB: u32 = 65_536;
const TIME_COST: u32 = 4;
const THREADS: u32 = 1;
const CURRENT_PREFIX: &str = "$argon2id$v=19$m=65536,t=4,p=1$";
/// A hash of no real password, checked when the username is unknown so a failed login takes as long either way.
const UNKNOWN_USER_HASH: &str =
    "$argon2id$v=19$m=65536,t=4,p=1$c1gwUlBtd0Z6RlJ1YTlpMw$LCUDNjlgS3Om6aJIhyXQ3qMSuTnin3Q0DBrt7oVHcj0";
const PLUS_TOKEN_TABLES: [&str; 3] = ["user_access_tokens", "user_remember_tokens", "user_sessions"];

/// Each argon2 run holds 64 MiB, so at most one per processor core runs at a time.
static ARGON2_SLOTS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(std::thread::available_parallelism().map_or(4, NonZeroUsize::get)));

/// Checks the password of the player a login named, as PHP `PasswordVerifier` does.
pub async fn attempt(user: Option<User>, password: &Password) -> laravel::Result<Option<User>> {
    let Some(user) = user else {
        matches(UNKNOWN_USER_HASH, password.as_str()).await;

        return Ok(None);
    };

    if !verify(&user, password).await? {
        return Ok(None);
    }

    User::find(user.id).await
}

/// Accepts argon2, bcrypt and the plain text Plus once stored, and replaces anything but a
/// current argon2id hash after a match, as PHP does through `Hash::needsRehash`.
pub async fn verify(user: &User, password: &Password) -> laravel::Result<bool> {
    let stored = user.password.as_str();

    if !matches(stored, password.as_str()).await {
        return Ok(false);
    }

    if !stored.starts_with(CURRENT_PREFIX) {
        store(user, password).await?;
    }

    Ok(true)
}

/// Whether the password matches a stored argon2 hash, bcrypt hash or plain-text password.
pub async fn matches(stored: &str, password: &str) -> bool {
    match stored {
        "" => false,
        _ if is_bcrypt(stored) => hash::check(password, stored).await,
        _ if stored.starts_with("$argon2") => {
            let (stored, password) = (stored.to_owned(), password.to_owned());

            run_argon2(move || argon2_matches(&stored, &password))
                .await
                .unwrap_or(false)
        }
        _ => constant_time_eq(stored.as_bytes(), password.as_bytes()),
    }
}

/// Hashes a password with argon2id and PHP's options, so PHP verifies it without rehashing.
pub async fn make(password: &Password) -> laravel::Result<PasswordHash> {
    let password = password.as_str().to_owned();

    run_argon2(move || {
        let salt = SaltString::encode_b64(&rand::random::<[u8; 16]>())
            .map_err(|error| laravel::Error::msg(error.to_string()))?;
        let hash = argon2id()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|error| laravel::Error::msg(error.to_string()))?;

        Ok(PasswordHash::from(hash.to_string()))
    })
    .await?
}

/// Stores a new password and ends every login made with the old one, as PHP `changePassword` does.
pub async fn change(user: &User, password: &Password) -> laravel::Result<User> {
    let user = store(user, password).await?;
    revoke_credentials(&user).await?;

    Ok(user)
}

/// Ends every login PHP and Plus issued under the old password.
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

/// Reset tokens are stored as a SHA-256 hash, as PHP does, so a database read gives no usable link.
pub fn hash_reset_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

async fn store(user: &User, password: &Password) -> laravel::Result<User> {
    let mut user = user.clone();
    let password = make(password).await?;

    update!(user { password: password }).await?;

    Ok(user)
}

async fn run_argon2<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> laravel::Result<T> {
    let _slot = ARGON2_SLOTS
        .acquire()
        .await
        .map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(task::spawn_blocking(work).await?)
}

fn argon2id() -> Argon2<'static> {
    let params = Params::new(MEMORY_KIB, TIME_COST, THREADS, None).expect("PHP's argon2id options are valid");

    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

fn argon2_matches(stored: &str, password: &str) -> bool {
    argon2::PasswordHash::new(stored)
        .is_ok_and(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
}

fn is_bcrypt(stored: &str) -> bool {
    ["$2y$", "$2b$", "$2a$"].iter().any(|prefix| stored.starts_with(prefix))
}

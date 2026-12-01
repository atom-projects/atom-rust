use app::http::handlers::sessions;
use app::models::User;
use app::support::php_crypt;
use laravel::db::{self, col, values};
use laravel::hash;
use laravel::testing::prelude::*;

#[laravel::test]
async fn players_log_in_with_their_username_and_password(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await
        .assert_ok()
        .assert_json(json!({ "two_factor": false }))
        .assert_authenticated_as(&player);

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "wrong" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_login_needs_a_username_and_a_password(app: Application) -> laravel::Result<()> {
    app.post(route!(sessions::store)?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username", "password"]);

    Ok(())
}

#[laravel::test]
async fn failed_logins_are_throttled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for _ in 0..5 {
        app.post(route!(sessions::store)?)
            .json(json!({ "username": player.username, "password": "wrong" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn players_log_out(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post(route!(sessions::destroy)?)
        .acting_as(&player)
        .await
        .assert_no_content()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn players_with_two_factor_must_pass_the_challenge_first(app: Application) -> laravel::Result<()> {
    let secret = php_crypt::encrypt("JBSWY3DPEHPK3PXP")?;
    let codes = php_crypt::encrypt("[]")?;
    let player = User::factory().two_factor(secret, codes).create().await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await
        .assert_ok()
        .assert_json(json!({ "two_factor": true }))
        .assert_session_has("login.id", player.id)
        .assert_guest();

    Ok(())
}

const PASSWORD_HASHED_BY_PHP_ARGON2ID: &str =
    "$argon2id$v=19$m=65536,t=4,p=1$c1gwUlBtd0Z6RlJ1YTlpMw$LCUDNjlgS3Om6aJIhyXQ3qMSuTnin3Q0DBrt7oVHcj0";
const PASSWORD_HASHED_BY_PHP_ARGON2I: &str =
    "$argon2i$v=19$m=65536,t=4,p=1$aC9HRnl6c2ZHMHR4dTZLZg$g7McjHriOlF9hbVPa8V5UkmmriYoKCWFXXorZMs8JKY";

async fn player_with_stored_password(stored: &str) -> laravel::Result<User> {
    let player = User::factory().create().await?;

    db::table("users")
        .filter(col("id").eq(player.id))
        .update(values! { password: stored })
        .await?;

    User::find_or_fail(player.id).await
}

async fn stored_password(player: &User) -> laravel::Result<String> {
    Ok(User::find_or_fail(player.id).await?.password.into_string())
}

#[laravel::test]
async fn a_plain_text_password_logs_in_and_is_replaced_by_a_bcrypt_hash(app: Application) -> laravel::Result<()> {
    let player = player_with_stored_password("Legacy-Pass-1!").await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "Legacy-Pass-1!" }))
        .await
        .assert_ok()
        .assert_json(json!({ "two_factor": false }))
        .assert_authenticated_as(&player);

    let stored = stored_password(&player).await?;
    assert!(stored.starts_with("$2y$"));
    assert!(hash::check("Legacy-Pass-1!", &stored).await);

    Ok(())
}

#[laravel::test]
async fn a_wrong_plain_text_password_is_rejected_and_kept(app: Application) -> laravel::Result<()> {
    let player = player_with_stored_password("Legacy-Pass-1!").await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "legacy-pass-1!" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"])
        .assert_guest();

    assert_eq!(stored_password(&player).await?, "Legacy-Pass-1!");

    Ok(())
}

#[laravel::test]
async fn argon2_hashes_made_by_php_log_in_and_are_replaced_by_bcrypt(app: Application) -> laravel::Result<()> {
    for stored in [PASSWORD_HASHED_BY_PHP_ARGON2ID, PASSWORD_HASHED_BY_PHP_ARGON2I] {
        let player = player_with_stored_password(stored).await?;

        app.post(route!(sessions::store)?)
            .json(json!({ "username": player.username, "password": "Legacy-Pass-1!" }))
            .await
            .assert_ok()
            .assert_authenticated_as(&player);

        assert!(hash::check("Legacy-Pass-1!", stored_password(&player).await?).await);
    }

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_for_an_argon2_hash_is_rejected(app: Application) -> laravel::Result<()> {
    let player = player_with_stored_password(PASSWORD_HASHED_BY_PHP_ARGON2ID).await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "wrong" }))
        .await
        .assert_unprocessable()
        .assert_guest();

    assert_eq!(stored_password(&player).await?, PASSWORD_HASHED_BY_PHP_ARGON2ID);

    Ok(())
}

#[laravel::test]
async fn an_empty_stored_password_never_logs_in(app: Application) -> laravel::Result<()> {
    let player = player_with_stored_password("").await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "anything" }))
        .await
        .assert_unprocessable()
        .assert_guest();

    Ok(())
}

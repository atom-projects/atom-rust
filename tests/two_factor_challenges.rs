use app::http::handlers::two_factor_challenges;
use app::models::User;
use app::support::php_crypt;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const SECRET: &str = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";
const SECRET_ENCRYPTED_BY_PHP: &str = "eyJpdiI6IjNoWk5HY3lTaWlRUnZodFZ5QmVkWWc9PSIsInZhbHVlIjoiQzdwTTZHMHZqbXdKZXlxcXN5Z2laVldkUHMzd05BT0ltajgweFp6bWlobkZ0YXFudGVGdUU4ZDJxTGVLTFNkSSIsIm1hYyI6ImQ5ZjAyNGQwYWIyN2Y3NWQ2ZDJjZDQyZDRiYjE3ZTU2MTRlNDE0MWQ3MzhlMDJhZjFkZDUzMzU5OTFmYTY5M2EiLCJ0YWciOiIifQ==";
const CODES_ENCRYPTED_BY_PHP: &str = "eyJpdiI6InhtT1ZYMUlBNE5aTXMxR2NjT2ZidEE9PSIsInZhbHVlIjoiYncrbU5BS2RSemZQeXRDWlVmMlJpZkJReHFubi9UaUxTNjk0WTM2Nk5QdVFGaW8zblh3b08vM0NOdGRaODVMcjRabUZVeU94NS9US2hvU29tTHVqZVE9PSIsIm1hYyI6ImI2MzY5NzkxMjE4Njg1MDIzZWJhMzQzMGJmMDU5MmVkODE2ZmFlYzVmMmJiMmYyZWQ4ZjI4MjAzZjg5MTczMjkiLCJ0YWciOiIifQ==";
const CODE_FROM_PHP: &str = "406058";
const CODE_FROM_PHP_TIME: i64 = 1_700_000_000;

async fn player_with_two_factor() -> laravel::Result<User> {
    User::factory()
        .two_factor(SECRET_ENCRYPTED_BY_PHP, CODES_ENCRYPTED_BY_PHP)
        .create()
        .await
}

fn pending_login(player: &User) -> serde_json::Value {
    json!({ "login": { "id": player.id, "remember": false } })
}

#[laravel::test]
async fn a_code_made_for_a_php_encrypted_secret_finishes_the_login(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;
    app.travel_to(Timestamp::from_second(CODE_FROM_PHP_TIME)?);

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_no_content()
        .assert_authenticated_as(&player)
        .assert_session_missing("login");

    Ok(())
}

#[laravel::test]
async fn a_code_from_the_step_before_is_still_accepted(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;
    app.travel_to(Timestamp::from_second(CODE_FROM_PHP_TIME + 30)?);

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_no_content()
        .assert_authenticated_as(&player);

    Ok(())
}

#[laravel::test]
async fn an_old_code_is_rejected(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;
    app.travel_to(Timestamp::from_second(CODE_FROM_PHP_TIME + 90)?);

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_code_cannot_be_used_twice(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;
    app.travel_to(Timestamp::from_second(CODE_FROM_PHP_TIME)?);

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_no_content();

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_challenge_without_a_pending_login_is_rejected(app: Application) -> laravel::Result<()> {
    player_with_two_factor().await?;
    app.travel_to(Timestamp::from_second(CODE_FROM_PHP_TIME)?);

    app.post(route!(two_factor_challenges::store)?)
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_recovery_code_finishes_the_login_once(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "recovery_code": "aaaaaaaaaa-bbbbbbbbbb" }))
        .await
        .assert_no_content()
        .assert_authenticated_as(&player);

    let stored = User::find_or_fail(player.id).await?.two_factor_recovery_codes.unwrap();
    let codes: Vec<String> = serde_json::from_str(&php_crypt::decrypt(&stored)?)?;
    assert_eq!(codes.len(), 2);
    assert!(!codes.contains(&"aaaaaaaaaa-bbbbbbbbbb".to_owned()));
    assert!(codes.contains(&"cccccccccc-dddddddddd".to_owned()));

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "recovery_code": "aaaaaaaaaa-bbbbbbbbbb" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);

    Ok(())
}

#[laravel::test]
async fn challenges_are_throttled(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;
    app.travel_to(Timestamp::from_second(CODE_FROM_PHP_TIME)?);

    for _ in 0..5 {
        app.post(route!(two_factor_challenges::store)?)
            .with_session(pending_login(&player))
            .json(json!({ "code": "000000" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(two_factor_challenges::store)?)
        .with_session(pending_login(&player))
        .json(json!({ "code": CODE_FROM_PHP }))
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn values_encrypted_here_keep_the_php_format(_app: Application) -> laravel::Result<()> {
    assert_eq!(php_crypt::decrypt(SECRET_ENCRYPTED_BY_PHP)?, SECRET);
    assert_eq!(php_crypt::decrypt(&php_crypt::encrypt("höt€l")?)?, "höt€l");
    assert_eq!(
        laravel::crypt::decrypt_string(&php_crypt::encrypt("höt€l")?)?,
        "s:8:\"höt€l\";"
    );

    Ok(())
}

#[laravel::test]
async fn a_logged_in_player_does_not_take_the_challenge(app: Application) -> laravel::Result<()> {
    let player = player_with_two_factor().await?;

    app.post(route!(two_factor_challenges::store)?)
        .acting_as(&player)
        .json(json!({ "code": "000000" }))
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    Ok(())
}

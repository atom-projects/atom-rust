use app::http::handlers::sessions;
use app::models::User;
use app::support::php_crypt;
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

use app::actions::passwords;
use app::http::handlers::sessions;
use app::models::User;
use app::support::php_crypt;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::TestResponse;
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

const PHP_ARGON2ID: &str =
    "$argon2id$v=19$m=65536,t=4,p=1$ZGIzRlo2eUllLkRvN09QRQ$nOfM0PNzoGlYy4SK0XCt8pGpun6sSmEWWyOUYZV74sA";
const PHP_ARGON2ID_OTHER_OPTIONS: &str =
    "$argon2id$v=19$m=1024,t=2,p=1$THVMTHVZendnbmN5V1BLeg$ms/wGyQBOoAXAqf5tZKSDS1eo4pC06cHBAX+JQhOnGA";
const PHP_ARGON2I: &str =
    "$argon2i$v=19$m=65536,t=4,p=1$aC9HRnl6c2ZHMHR4dTZLZg$g7McjHriOlF9hbVPa8V5UkmmriYoKCWFXXorZMs8JKY";
const PHP_BCRYPT: &str = "$2y$10$H2RifLjFDxyl7DLo4aqV7OpE54Vi6mHGR54a/Xx9ItbSyXWy/2MwO";
const CURRENT_ARGON2ID: &str = "$argon2id$v=19$m=65536,t=4,p=1$";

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

async fn log_in(app: &Application, player: &User, password: &str) -> laravel::Result<TestResponse> {
    Ok(app
        .post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": password }))
        .await)
}

#[laravel::test]
async fn a_current_php_argon2id_hash_logs_in_and_is_kept(app: Application) -> laravel::Result<()> {
    let player = player_with_stored_password(PHP_ARGON2ID).await?;

    log_in(&app, &player, "Secret123!")
        .await?
        .assert_ok()
        .assert_json(json!({ "two_factor": false }))
        .assert_authenticated_as(&player);

    assert_eq!(stored_password(&player).await?, PHP_ARGON2ID);

    Ok(())
}

#[laravel::test]
async fn older_hashes_and_plain_text_log_in_and_become_argon2id(app: Application) -> laravel::Result<()> {
    let older = [
        (PHP_BCRYPT, "Secret123!"),
        (PHP_ARGON2I, "Legacy-Pass-1!"),
        (PHP_ARGON2ID_OTHER_OPTIONS, "Secret123!"),
        ("Legacy-Pass-1!", "Legacy-Pass-1!"),
    ];

    for (stored, password) in older {
        let player = player_with_stored_password(stored).await?;

        log_in(&app, &player, password)
            .await?
            .assert_ok()
            .assert_authenticated_as(&player);

        let rehashed = stored_password(&player).await?;
        assert!(
            rehashed.starts_with(CURRENT_ARGON2ID),
            "{stored} was replaced by {rehashed}"
        );
        assert!(passwords::matches(&rehashed, password).await);
    }

    Ok(())
}

#[laravel::test]
async fn wrong_passwords_are_rejected_for_every_stored_kind(app: Application) -> laravel::Result<()> {
    for stored in [PHP_ARGON2ID, PHP_ARGON2I, PHP_BCRYPT, "Legacy-Pass-1!", ""] {
        let player = player_with_stored_password(stored).await?;

        log_in(&app, &player, "legacy-pass-1!")
            .await?
            .assert_unprocessable()
            .assert_invalid(&["username"])
            .assert_guest();

        assert_eq!(stored_password(&player).await?, stored);
    }

    Ok(())
}

#[laravel::test]
async fn an_unknown_username_is_rejected(app: Application) -> laravel::Result<()> {
    app.post(route!(sessions::store)?)
        .json(json!({ "username": "nobody", "password": "Secret123!" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_logged_in_player_cannot_log_in_again(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let other = User::factory().create().await?;

    app.post(route!(sessions::store)?)
        .acting_as(&player)
        .json(json!({ "username": other.username, "password": "password" }))
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_log_out(app: Application) -> laravel::Result<()> {
    app.post(route!(sessions::destroy)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn accented_spellings_of_a_username_share_its_login_limit(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "loginlimit" }).await?;

    for _ in 0..5 {
        app.post(route!(sessions::store)?)
            .json(json!({ "username": "loginlimit", "password": "wrong" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(sessions::store)?)
        .json(json!({ "username": "lóginlimit", "password": "password" }))
        .await
        .assert_too_many_requests()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn logins_from_one_address_are_throttled_across_usernames(app: Application) -> laravel::Result<()> {
    app.freeze_time();

    for attempt in 0..30 {
        app.post(route!(sessions::store)?)
            .json(json!({ "username": format!("nobody{attempt}"), "password": "wrong" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(sessions::store)?)
        .json(json!({ "username": "nobody-else", "password": "wrong" }))
        .await
        .assert_too_many_requests();

    Ok(())
}

fn app_with_captcha_keys() -> Application {
    app::testing::configure()
        .with_envs([
            ("GOOGLE_RECAPTCHA_SITE_KEY", "recaptcha-site-key"),
            ("GOOGLE_RECAPTCHA_SECRET_KEY", "recaptcha-secret"),
            ("TURNSTILE_SITE_KEY", "turnstile-site-key"),
            ("TURNSTILE_SECRET_KEY", "turnstile-secret"),
        ])
        .create()
}

async fn switch_on(setting: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: setting, value: "1", comment: "" })
        .await?;

    app::models::Settings::forget().await
}

fn solved_only(request: &client::Request) -> serde_json::Value {
    json!({ "success": request.data()["response"] == "solved-token" })
}

#[laravel::test(app = app_with_captcha_keys)]
async fn an_enabled_turnstile_guards_the_login(app: Application) -> laravel::Result<()> {
    switch_on("cloudflare_turnstile_enabled").await?;
    let http = client::fake()
        .with("challenges.cloudflare.com/turnstile/v0/siteverify", solved_only)
        .prevent_stray_requests();
    let player = User::factory().create().await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("cf-turnstile-response", "Please verify that you are not a robot.")])
        .assert_guest();
    http.assert_nothing_sent();

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password", "cf-turnstile-response": "failed-token" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"])
        .assert_guest();

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password", "cf-turnstile-response": "solved-token" }))
        .await
        .assert_ok()
        .assert_authenticated_as(&player);
    http.assert_sent(|request| {
        request.data()["secret"] == "turnstile-secret"
            && request.data()["response"] == "solved-token"
            && request.data()["remoteip"] == "127.0.0.1"
    });

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn an_enabled_recaptcha_guards_the_login(app: Application) -> laravel::Result<()> {
    switch_on("google_recaptcha_enabled").await?;
    let _http = client::fake()
        .with("www.google.com/recaptcha/api/siteverify", solved_only)
        .prevent_stray_requests();
    let player = User::factory().create().await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password", "g-recaptcha-response": "failed-token" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["g-recaptcha-response"])
        .assert_guest();

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password", "g-recaptcha-response": "solved-token" }))
        .await
        .assert_ok()
        .assert_authenticated_as(&player);

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn a_refused_captcha_does_not_count_as_a_failed_login(app: Application) -> laravel::Result<()> {
    switch_on("cloudflare_turnstile_enabled").await?;
    let _http = client::fake()
        .with("challenges.cloudflare.com/turnstile/v0/siteverify", solved_only)
        .prevent_stray_requests();
    let player = User::factory().create().await?;

    for _ in 0..6 {
        app.post(route!(sessions::store)?)
            .json(json!({ "username": player.username, "password": "password" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password", "cf-turnstile-response": "solved-token" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_captcha_switched_on_without_keys_does_not_block_the_login(app: Application) -> laravel::Result<()> {
    switch_on("cloudflare_turnstile_enabled").await?;
    switch_on("google_recaptcha_enabled").await?;
    let http = client::fake().prevent_stray_requests();
    let player = User::factory().create().await?;

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await
        .assert_ok()
        .assert_authenticated_as(&player);
    http.assert_nothing_sent();

    Ok(())
}

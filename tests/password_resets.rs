use app::actions::passwords;
use app::http::handlers::{password_reset_links, password_resets};
use app::mail::ResetPassword;
use app::models::User;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

const NOW: i64 = 1_800_000_000;

fn app_with_frontend() -> Application {
    app::testing::configure()
        .with_env("ATOM_FRONTEND_URL", "https://frontend.example.com/")
        .create()
}

async fn is_new_hash_of(stored: &str, password: &str) -> bool {
    stored.starts_with("$argon2id$v=19$m=65536,t=4,p=1$") && passwords::matches(stored, password).await
}

fn hashed(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

async fn request_link(app: &Application, player: &User) -> laravel::Result<String> {
    let mail = mail::fake();

    app.post(route!(password_reset_links::store)?)
        .json(json!({ "mail": player.mail }))
        .await
        .assert_ok();

    Ok(mail.queued::<ResetPassword>()[0].mailable().token.clone())
}

#[laravel::test(app = app_with_frontend)]
async fn a_reset_link_is_mailed_with_a_hashed_token(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let mail = mail::fake();

    app.post(route!(password_reset_links::store)?)
        .json(json!({ "mail": player.mail }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "message": "We have e-mailed your password reset link!" }));

    let emails = mail.queued::<ResetPassword>();
    assert_eq!(emails.len(), 1);
    let token = emails[0].mailable().token.clone();
    let link = format!("https://frontend.example.com/reset-password/{token}");
    mail.assert_queued_where::<ResetPassword>(|email| {
        email.has_to(player.mail.as_deref().unwrap())
            && email.subject() == "Reset Password"
            && email.html().is_some_and(|html| html.contains(&link))
    });

    app.assert_database_has(
        "website_password_resets",
        json!({ "email": player.mail, "token": hashed(&token) }),
    )
    .await;
    app.assert_database_missing("website_password_resets", json!({ "token": token }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_new_link_replaces_the_old_one(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    let first = request_link(&app, &player).await?;
    app.travel(61.seconds());
    let second = request_link(&app, &player).await?;

    assert_ne!(first, second);
    app.assert_database_count("website_password_resets", 1).await;
    app.assert_database_has("website_password_resets", json!({ "token": hashed(&second) }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_mail_gets_at_most_one_reset_link_a_minute(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let first = request_link(&app, &player).await?;
    let mail = mail::fake();

    app.post(route!(password_reset_links::store)?)
        .json(json!({ "mail": player.mail }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "message": "We have e-mailed your password reset link!" }));

    mail.assert_nothing_sent();
    app.assert_database_has("website_password_resets", json!({ "token": hashed(&first) }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_unknown_mail_gets_the_same_answer_and_no_mail(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post(route!(password_reset_links::store)?)
        .json(json!({ "mail": "nobody@example.com" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "message": "We have e-mailed your password reset link!" }));

    mail.assert_nothing_sent();
    app.assert_database_empty("website_password_resets").await;

    Ok(())
}

#[laravel::test]
async fn a_reset_link_needs_a_valid_mail(app: Application) -> laravel::Result<()> {
    for body in [json!({}), json!({ "mail": "not-an-email" })] {
        app.post(route!(password_reset_links::store)?)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_invalid(&["mail"]);
    }

    Ok(())
}

#[laravel::test]
async fn a_token_resets_the_password_once(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    db::table("users")
        .filter(col("id").eq(player.id))
        .update(values! { auth_ticket: "old-ticket", website_remember_token: "old-token" })
        .await?;
    let token = request_link(&app, &player).await?;

    app.post(route!(password_resets::store, token = &token)?)
        .json(json!({ "password": "password", "password_confirmation": "password" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password"]);
    app.assert_database_has("website_password_resets", json!({ "token": hashed(&token) }))
        .await;

    app.post(route!(password_resets::store, token = &token)?)
        .json(json!({ "password": "N3wPassword!", "password_confirmation": "N3wPassword!" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "message": "Your password has been successfully reset!" }));

    let stored = User::find_or_fail(player.id).await?;
    assert!(is_new_hash_of(stored.password.as_str(), "N3wPassword!").await);
    assert!(stored.auth_ticket.is_none());
    app.assert_database_missing(
        "users",
        json!({ "id": player.id, "website_remember_token": "old-token" }),
    )
    .await;
    app.assert_database_empty("website_password_resets").await;

    app.post(route!(password_resets::store, token = &token)?)
        .json(json!({ "password": "An0therPass!", "password_confirmation": "An0therPass!" }))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({ "code": "invalid_reset_token", "message": "This token has expired!" }));
    assert!(is_new_hash_of(User::find_or_fail(player.id).await?.password.as_str(), "N3wPassword!").await);

    Ok(())
}

#[laravel::test]
async fn an_expired_token_is_rejected_and_deleted(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);
    db::table("website_password_resets")
        .insert(values! {
            email: player.mail.clone(),
            token: hashed("expired-token"),
            created_at: Timestamp::from_second(NOW - 16 * 60)?,
        })
        .await?;

    app.post(route!(password_resets::store, token = "expired-token")?)
        .json(json!({ "password": "N3wPassword!", "password_confirmation": "N3wPassword!" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "invalid_reset_token");

    app.assert_database_empty("website_password_resets").await;
    assert!(passwords::matches(User::find_or_fail(player.id).await?.password.as_str(), "password").await);

    Ok(())
}

#[laravel::test]
async fn a_token_inside_its_lifetime_still_works(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);
    db::table("website_password_resets")
        .insert(values! {
            email: player.mail.clone(),
            token: hashed("fresh-token"),
            created_at: Timestamp::from_second(NOW - 14 * 60)?,
        })
        .await?;

    app.post(route!(password_resets::store, token = "fresh-token")?)
        .json(json!({ "password": "N3wPassword!", "password_confirmation": "N3wPassword!" }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_unknown_token_is_rejected(app: Application) -> laravel::Result<()> {
    app.post(route!(password_resets::store, token = "unknown")?)
        .json(json!({ "password": "N3wPassword!", "password_confirmation": "N3wPassword!" }))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "invalid_reset_token");

    Ok(())
}

#[laravel::test]
async fn logged_in_players_cannot_use_the_reset_routes(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let mail = mail::fake();

    app.post(route!(password_reset_links::store)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail }))
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn reset_requests_are_throttled(app: Application) -> laravel::Result<()> {
    for _ in 0..6 {
        app.post(route!(password_reset_links::store)?)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }

    app.post(route!(password_resets::store, token = "any")?)
        .json(json!({}))
        .await
        .assert_too_many_requests();

    Ok(())
}

fn app_with_turnstile_keys() -> Application {
    app::testing::configure()
        .with_envs([
            ("ATOM_FRONTEND_URL", "https://frontend.example.com/"),
            ("TURNSTILE_SITE_KEY", "turnstile-site-key"),
            ("TURNSTILE_SECRET_KEY", "turnstile-secret"),
        ])
        .create()
}

async fn switch_on_turnstile() -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: "cloudflare_turnstile_enabled", value: "1", comment: "" })
        .await?;

    app::models::Settings::forget().await
}

fn fake_turnstile() -> client::HttpFake {
    client::fake()
        .with(
            "challenges.cloudflare.com/turnstile/v0/siteverify",
            |request: &client::Request| json!({ "success": request.data()["response"] == "solved-token" }),
        )
        .prevent_stray_requests()
}

#[laravel::test(app = app_with_turnstile_keys)]
async fn an_enabled_turnstile_guards_reset_links(app: Application) -> laravel::Result<()> {
    switch_on_turnstile().await?;
    let _http = fake_turnstile();
    let mail = mail::fake();
    let player = User::factory().create().await?;

    app.post(route!(password_reset_links::store)?)
        .json(json!({ "mail": player.mail }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"]);
    assert!(mail.queued::<ResetPassword>().is_empty());

    app.post(route!(password_reset_links::store)?)
        .json(json!({ "mail": player.mail, "cf-turnstile-response": "solved-token" }))
        .await
        .assert_ok();
    assert_eq!(mail.queued::<ResetPassword>().len(), 1);

    Ok(())
}

#[laravel::test(app = app_with_turnstile_keys)]
async fn an_enabled_turnstile_guards_new_passwords(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let token = request_link(&app, &player).await?;
    switch_on_turnstile().await?;
    let _http = fake_turnstile();
    let form = json!({ "password": "N3wPassword!", "password_confirmation": "N3wPassword!" });

    app.post(route!(password_resets::store, token = token.as_str())?)
        .json(form.clone())
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"]);

    let mut solved = form;
    solved["cf-turnstile-response"] = json!("solved-token");
    app.post(route!(password_resets::store, token = token.as_str())?)
        .json(solved)
        .await
        .assert_successful();

    Ok(())
}

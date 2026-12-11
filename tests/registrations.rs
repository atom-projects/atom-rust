use app::actions::passwords;
use app::http::handlers::registrations;
use app::jobs::{SendRegisteredUserWebhook, is_discord_webhook};
use app::models::User;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::queue;
use laravel::testing::prelude::*;
use serde_json::Value;

const WEBHOOK_URL: &str = "https://discord.com/api/webhooks/123456/secret-token";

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

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: key, value: value, comment: "" })
        .await?;

    app::models::Settings::forget().await?;

    Ok(())
}

async fn install_hotel() -> laravel::Result<()> {
    db::table("roles")
        .insert(values! { slug: "vip", name: "VIP", security_level: 1 })
        .await?;
    db::table("roles")
        .insert(values! { slug: "user", name: "User", security_level: 1 })
        .await?;
    db::table("roles")
        .insert(values! { slug: "staff", name: "Staff", security_level: 5 })
        .await?;
    set_setting("max_accounts_per_ip", "10").await
}

fn form(overrides: Value) -> Value {
    let mut form = json!({
        "username": "Tester",
        "mail": "tester@example.com",
        "password": "Sup3rSecret!",
        "password_confirmation": "Sup3rSecret!",
        "terms": true,
    });
    for (key, value) in overrides.as_object().unwrap() {
        form[key] = value.clone();
    }

    form
}

async fn registered(username: &str) -> laravel::Result<Option<User>> {
    User::first_where(User::username.eq(username)).await
}

#[laravel::test]
async fn a_visitor_registers_a_plus_player(app: Application) -> laravel::Result<()> {
    install_hotel().await?;

    let response = app.post(route!(registrations::store)?).json(form(json!({}))).await;

    let user = registered("Tester").await?.expect("the player exists");
    response.assert_created().assert_authenticated_as(&user);

    assert_eq!(user.mail.as_deref(), Some("tester@example.com"));
    assert_eq!(user.motto.as_deref(), Some("Welcome to the hotel!"));
    assert_eq!(
        user.look.as_deref(),
        Some("hr-100-61.hd-180-1.ch-210-66.lg-270-110.sh-305-62")
    );
    assert_eq!(user.credits, Some(1000));
    assert_eq!(user.ip_reg.as_deref(), Some("127.0.0.1"));
    assert_eq!(user.ip_last.as_deref(), Some("127.0.0.1"));
    assert!(user.account_created.is_some());
    assert!(user.last_login > 0);
    let referral_code = user.referral_code.clone().unwrap();
    assert_eq!(referral_code.len(), user.id.to_string().len() + 8);
    assert!(referral_code.starts_with(&user.id.to_string()));
    assert!(user.password.as_str().starts_with("$argon2id$v=19$m=65536,t=4,p=1$"));
    assert!(passwords::matches(user.password.as_str(), "Sup3rSecret!").await);

    let member_role: i64 = db::table("roles")
        .filter(col("slug").eq("user"))
        .value("id")
        .await?
        .unwrap();
    app.assert_database_has("user_roles", json!({ "user_id": user.id, "role_id": member_role }))
        .await;
    app.assert_database_count("user_roles", 1).await;
    app.assert_database_has("users_settings", json!({ "user_id": user.id, "home_room": 0 }))
        .await;
    app.assert_database_has("user_statistics", json!({ "id": user.id }))
        .await;
    app.assert_database_empty("website_registration_locks").await;
    app.assert_database_empty("user_currencies").await;

    Ok(())
}

#[laravel::test]
async fn a_new_player_starts_with_the_configured_values(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("start_motto", "Hello from the settings").await?;
    set_setting("start_look", "hd-180-1").await?;
    set_setting("start_credits", "25").await?;
    set_setting("start_duckets", "30").await?;
    set_setting("start_diamonds", "40").await?;
    set_setting("start_points", "50").await?;
    set_setting("hotel_home_room", "999").await?;
    let background: i64 = db::table("home_items")
        .insert_get_id(values! { type: "b", name: "Blue", image: "blue.png", price: 0 }, "id")
        .await?;
    let widget: i64 = db::table("home_items")
        .insert_get_id(
            values! { type: "w", name: "My Profile", image: "profile.png", price: 0 },
            "id",
        )
        .await?;

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_created();

    let user = registered("Tester").await?.unwrap();
    assert_eq!(user.motto.as_deref(), Some("Hello from the settings"));
    assert_eq!(user.look.as_deref(), Some("hd-180-1"));
    assert_eq!(user.credits, Some(25));
    for (kind, amount) in [(0, 30), (5, 40), (103, 50)] {
        app.assert_database_has(
            "user_currencies",
            json!({ "user_id": user.id, "type": kind, "amount": amount }),
        )
        .await;
    }
    app.assert_database_has("users_settings", json!({ "user_id": user.id, "home_room": 0 }))
        .await;
    app.assert_database_has(
        "user_home_items",
        json!({ "user_id": user.id, "home_item_id": background, "x": 0, "y": 0, "placed": 1 }),
    )
    .await;
    app.assert_database_has(
        "user_home_items",
        json!({ "user_id": user.id, "home_item_id": widget, "x": 300, "y": 100, "z": 1, "theme": "default" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_registration_is_validated(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    let taken = User::factory().create().await?;

    app.post(route!(registrations::store)?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username", "mail", "password", "terms"]);

    let invalid_forms = [
        (
            json!({ "password": "password", "password_confirmation": "password" }),
            "password",
        ),
        (
            json!({ "password": "Sup3rSecret!x", "password_confirmation": "Sup3rSecret!" }),
            "password",
        ),
        (json!({ "mail": "not-an-email" }), "mail"),
        (json!({ "mail": taken.mail }), "mail"),
        (json!({ "username": taken.username }), "username"),
        (json!({ "username": "bad name!" }), "username"),
        (json!({ "username": "x".repeat(126) }), "username"),
        (json!({ "terms": false }), "terms"),
        (json!({ "referral_code": "x".repeat(256) }), "referral_code"),
    ];
    for (client, (overrides, field)) in (1..).zip(invalid_forms) {
        app.post(route!(registrations::store)?)
            .with_ip([10, 0, 0, client])
            .json(form(overrides))
            .await
            .assert_unprocessable()
            .assert_invalid(&[field]);
    }

    assert!(registered("Tester").await?.is_none());
    app.assert_database_count("users", 1).await;

    Ok(())
}

#[laravel::test]
async fn the_username_follows_the_hotel_pattern_and_wordfilter(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("username_regex", "/^[a-z]+$/i").await?;
    set_setting("website_wordfilter_enabled", "1").await?;
    db::table("website_wordfilter")
        .insert(values! { word: "bobba" })
        .await?;

    app.post(route!(registrations::store)?)
        .json(form(json!({ "username": "Tester2" })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"]);

    app.post(route!(registrations::store)?)
        .json(form(json!({ "username": "BobbaFan" })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"]);

    app.post(route!(registrations::store)?)
        .json(form(json!({ "username": "TESTER" })))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn registration_is_blocked_when_disabled(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("disable_registration", "1").await?;

    app.post(route!(registrations::store)?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("registration", "Registration is disabled.")])
        .assert_valid(&["username"]);

    app.assert_database_empty("users").await;

    Ok(())
}

#[laravel::test]
async fn the_per_ip_account_cap_is_enforced(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    db::table("website_settings")
        .filter(col("key").eq("max_accounts_per_ip"))
        .update(values! { value: "1" })
        .await?;
    User::factory().create().ip_reg("127.0.0.1").await?;

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("registration", "You have reached the max amount of allowed account")]);

    assert!(registered("Tester").await?.is_none());
    app.assert_database_empty("website_registration_locks").await;

    Ok(())
}

#[laravel::test]
async fn a_registration_without_a_plus_role_leaves_nothing_behind(app: Application) -> laravel::Result<()> {
    set_setting("max_accounts_per_ip", "10").await?;

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_server_error()
        .assert_guest();

    assert!(registered("Tester").await?.is_none());
    app.assert_database_empty("website_registration_locks").await;

    Ok(())
}

#[laravel::test]
async fn the_discord_webhook_is_queued_only_when_enabled(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    let queue = queue::fake();

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_created();
    queue.assert_nothing_pushed();

    set_setting("enable_discord_webhook", "1").await?;
    app.post(route!(registrations::store)?)
        .json(form(json!({ "username": "Second", "mail": "second@example.com" })))
        .await
        .assert_created();

    queue.assert_pushed_where::<SendRegisteredUserWebhook>(|job| {
        job.username == "Second" && job.ip == "127.0.0.1" && job.email == "second@example.com"
    });

    Ok(())
}

#[laravel::test]
async fn a_required_beta_code_cannot_be_omitted_or_reused(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("requires_beta_code", "1").await?;
    db::table("website_beta_codes")
        .insert(values! { code: "PRIVATE-BETA" })
        .await?;

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_unprocessable()
        .assert_invalid(&["beta_code"]);

    app.post(route!(registrations::store)?)
        .json(form(json!({ "beta_code": "UNKNOWN" })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("beta_code", "The beta code is invalid.")]);

    app.post(route!(registrations::store)?)
        .json(form(json!({ "beta_code": "PRIVATE-BETA" })))
        .await
        .assert_created();
    let user = registered("Tester").await?.unwrap();
    app.assert_database_has(
        "website_beta_codes",
        json!({ "code": "PRIVATE-BETA", "user_id": user.id }),
    )
    .await;
    app.assert_database_empty("website_registration_locks").await;

    app.post(route!(registrations::store)?)
        .json(form(
            json!({ "username": "Second", "mail": "second@example.com", "beta_code": "PRIVATE-BETA" }),
        ))
        .await
        .assert_unprocessable()
        .assert_invalid(&["beta_code"]);
    assert!(registered("Second").await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_referral_from_another_address_counts_for_the_referrer(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    let referrer = User::factory()
        .create()
        .referral_code("1abcdefgh")
        .ip_reg("10.0.0.1")
        .ip_last("10.0.0.2")
        .await?;
    let neighbour = User::factory()
        .create()
        .referral_code("2abcdefgh")
        .ip_reg("10.0.0.3")
        .ip_last("127.0.0.1")
        .await?;

    app.post(route!(registrations::store)?)
        .json(form(json!({ "referral_code": "1abcdefgh" })))
        .await
        .assert_created();
    let tester = registered("Tester").await?.unwrap();
    app.assert_database_has(
        "user_referrals",
        json!({ "user_id": referrer.id, "referrals_total": 1 }),
    )
    .await;
    app.assert_database_has(
        "referrals",
        json!({ "user_id": referrer.id, "referred_user_id": tester.id, "referred_user_ip": "127.0.0.1" }),
    )
    .await;

    for (username, code) in [("Second", "2abcdefgh"), ("Third", "unknown")] {
        app.post(route!(registrations::store)?)
            .json(form(json!({
                "username": username,
                "mail": format!("{username}@example.com"),
                "referral_code": code,
            })))
            .await
            .assert_created();
    }

    app.assert_database_missing("user_referrals", json!({ "user_id": neighbour.id }))
        .await;
    app.assert_database_count("referrals", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_logged_in_player_cannot_register_again(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    let player = User::factory().create().await?;

    app.post(route!(registrations::store)?)
        .acting_as(&player)
        .json(form(json!({})))
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    assert!(registered("Tester").await?.is_none());

    Ok(())
}

#[laravel::test]
async fn registrations_are_throttled(app: Application) -> laravel::Result<()> {
    install_hotel().await?;

    for _ in 0..6 {
        app.post(route!(registrations::store)?)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }

    app.post(route!(registrations::store)?)
        .json(json!({}))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn an_enabled_recaptcha_is_verified_with_google(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("google_recaptcha_enabled", "1").await?;
    let http = client::fake()
        .with(
            "www.google.com/recaptcha/api/siteverify",
            |request: &client::Request| {
                if request.data()["response"] == "verified-token" {
                    json!({ "success": true })
                } else {
                    json!({ "success": false })
                }
            },
        )
        .prevent_stray_requests();

    for token in [json!(null), json!("   "), json!(["unexpected"])] {
        app.post(route!(registrations::store)?)
            .json(form(json!({ "g-recaptcha-response": token })))
            .await
            .assert_unprocessable()
            .assert_invalid(&["g-recaptcha-response"])
            .assert_guest();
    }
    http.assert_nothing_sent();

    app.post(route!(registrations::store)?)
        .json(form(json!({ "g-recaptcha-response": "rejected-token" })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("g-recaptcha-response", "The Google recaptcha was not successful.")]);

    app.post(route!(registrations::store)?)
        .json(form(json!({ "g-recaptcha-response": "verified-token" })))
        .await
        .assert_created()
        .assert_authenticated();
    http.assert_sent(|request| {
        request.url() == "https://www.google.com/recaptcha/api/siteverify"
            && request.data()["secret"] == "recaptcha-secret"
            && request.data()["response"] == "verified-token"
    });

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn an_enabled_turnstile_is_verified_with_cloudflare(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    let http = client::fake()
        .with(
            "challenges.cloudflare.com/turnstile/v0/siteverify",
            |request: &client::Request| {
                if request.data()["response"] == "verified-token" {
                    json!({ "success": true })
                } else {
                    json!({ "success": false, "error-codes": ["timeout-or-duplicate"] })
                }
            },
        )
        .prevent_stray_requests();

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("cf-turnstile-response", "Please verify that you are not a robot.")]);
    http.assert_nothing_sent();

    app.post(route!(registrations::store)?)
        .json(form(json!({ "cf-turnstile-response": "used-token" })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[(
            "cf-turnstile-response",
            "The response parameter has already been validated before.",
        )]);

    app.post(route!(registrations::store)?)
        .json(form(json!({ "cf-turnstile-response": "verified-token" })))
        .await
        .assert_created();
    http.assert_sent(|request| {
        request.data()["secret"] == "turnstile-secret" && request.data()["response"] == "verified-token"
    });

    Ok(())
}

#[laravel::test]
async fn an_enabled_turnstile_without_a_secret_does_not_block_registration(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    let http = client::fake().prevent_stray_requests();

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_created()
        .assert_authenticated();
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_webhook_job_posts_the_registration_to_discord(app: Application) -> laravel::Result<()> {
    set_setting("discord_webhook_url", WEBHOOK_URL).await?;
    set_setting("hotel_name", "Atom").await?;
    let http = client::fake().with("discord.com/*", 204);

    app.job(SendRegisteredUserWebhook {
        username: "Tester".into(),
        ip: "127.0.0.1".into(),
        email: "tester@example.com".into(),
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request.url() == WEBHOOK_URL
            && request.data()
                == json!({
                    "username": "Atom Bot",
                    "content": "User: Tester has just registered, with the IP: 127.0.0.1 and E-mail: tester@example.com",
                })
    });

    Ok(())
}

#[laravel::test]
async fn the_webhook_job_skips_an_invalid_url_and_fails_on_errors(app: Application) -> laravel::Result<()> {
    let job = || SendRegisteredUserWebhook {
        username: "Tester".into(),
        ip: "127.0.0.1".into(),
        email: "tester@example.com".into(),
    };
    let http = client::fake().with("discord.com/*", 500);

    set_setting("discord_webhook_url", "https://evil.example/api/webhooks/1/token").await?;
    app.job(job()).await.assert_succeeded();
    http.assert_nothing_sent();

    db::table("website_settings")
        .filter(col("key").eq("discord_webhook_url"))
        .update(values! { value: WEBHOOK_URL })
        .await?;
    app::models::Settings::forget().await?;
    app.job(job()).await.assert_failed();

    Ok(())
}

#[laravel::test]
async fn only_discord_webhook_urls_are_accepted(_app: Application) -> laravel::Result<()> {
    assert!(is_discord_webhook(WEBHOOK_URL));
    assert!(is_discord_webhook(
        "https://canary.discord.com/api/v10/webhooks/1/abc_DEF-1.2/"
    ));
    assert!(is_discord_webhook("https://discordapp.com/api/webhooks/1/token"));

    for url in [
        "http://discord.com/api/webhooks/1/token",
        "https://discord.com.evil.example/api/webhooks/1/token",
        "https://user@discord.com/api/webhooks/1/token",
        "https://discord.com:8443/api/webhooks/1/token",
        "https://discord.com/api/webhooks/1/token?wait=true",
        "https://discord.com/api/webhooks/1/token#part",
        "https://discord.com/api/webhooks/abc/token",
        "https://discord.com/api/users/1/token",
    ] {
        assert!(!is_discord_webhook(url), "{url} must be rejected");
    }

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn turnstile_refuses_a_token_longer_than_cloudflare_allows(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    let http = client::fake().prevent_stray_requests();

    app.post(route!(registrations::store)?)
        .json(form(json!({ "cf-turnstile-response": "a".repeat(2049) })))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("cf-turnstile-response", "Please verify that you are not a robot.")]);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn turnstile_refuses_the_form_when_cloudflare_fails(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    let _http = client::fake()
        .with(
            "challenges.cloudflare.com/turnstile/v0/siteverify",
            client::response().status(500).json(json!({ "success": true })),
        )
        .prevent_stray_requests();

    app.post(route!(registrations::store)?)
        .json(form(json!({ "cf-turnstile-response": "solved-token" })))
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"]);

    Ok(())
}

fn app_with_secrets_only() -> Application {
    app::testing::configure()
        .with_envs([
            ("GOOGLE_RECAPTCHA_SECRET_KEY", "recaptcha-secret"),
            ("TURNSTILE_SECRET_KEY", "turnstile-secret"),
        ])
        .create()
}

#[laravel::test(app = app_with_secrets_only)]
async fn a_captcha_without_a_site_key_does_not_block_registration(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    set_setting("google_recaptcha_enabled", "1").await?;
    let http = client::fake().prevent_stray_requests();

    app.post(route!(registrations::store)?)
        .json(form(json!({})))
        .await
        .assert_created();
    http.assert_nothing_sent();

    Ok(())
}

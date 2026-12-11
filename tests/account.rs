use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use app::actions::{passwords, two_factor};
use app::http::handlers::{
    account, account_passwords, account_sessions, password_confirmations, referral_claims, sessions,
    two_factor_authentication, two_factor_confirmations,
};
use app::models::User;
use app::services::rcon::RconClient;
use app::support::php_crypt;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use totp_rs::{Algorithm, Builder, Secret};

const NOW: i64 = 1_800_000_000;

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: key, value: value, comment: "" })
        .await?;

    Ok(())
}

async fn set_permission(permission: &str, min_rank: &str) -> laravel::Result<()> {
    db::table("website_permissions")
        .insert(values! { permission: permission, min_rank: min_rank })
        .await?;

    Ok(())
}

/// Sets the rank both ways Plus stores it: the `users.rank` column and an active role.
async fn player_with_rank(level: u8) -> laravel::Result<User> {
    let player = User::factory().ranked(u32::from(level)).create().await?;
    let role: i64 = db::table("roles")
        .insert_get_id(
            values! { slug: format!("level-{level}"), name: format!("Level {level}"), security_level: level },
            "id",
        )
        .await?;
    db::table("user_roles")
        .insert(values! { user_id: player.id, role_id: role })
        .await?;

    Ok(player)
}

async fn give_currency(player: &User, kind: i32, amount: i32) -> laravel::Result<()> {
    db::table("user_currencies")
        .insert(values! { user_id: player.id, type: kind, amount: amount })
        .await?;

    Ok(())
}

async fn befriend(player: &User, friend: &User) -> laravel::Result<()> {
    db::table("messenger_friendships")
        .insert(values! { user_one_id: friend.id, user_two_id: player.id })
        .await?;

    Ok(())
}

fn confirmed_password() -> serde_json::Value {
    confirmed_password_at(NOW)
}

fn confirmed_password_at(time: i64) -> serde_json::Value {
    json!({ "auth": { "password_confirmed_at": time } })
}

fn code_for(encrypted_secret: &str, time: i64) -> laravel::Result<String> {
    let secret = Secret::try_from_base32(php_crypt::decrypt(encrypted_secret)?).unwrap();
    let totp = Builder::new()
        .with_algorithm(Algorithm::SHA1)
        .with_digits(6)
        .with_step_duration(30)
        .with_secret(secret)
        .build_noncompliant();

    Ok(totp.generate(u64::try_from(time).unwrap()).to_string())
}

async fn is_new_hash_of(stored: &str, password: &str) -> bool {
    stored.starts_with("$argon2id$v=19$m=65536,t=4,p=1$") && passwords::matches(stored, password).await
}

async fn fresh(player: &User) -> laravel::Result<User> {
    User::find_or_fail(player.id).await
}

fn count_queries() -> Arc<AtomicUsize> {
    let count = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&count);
    db::listen(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
    });

    count
}

#[laravel::test]
async fn the_account_page_reads_each_value_once(app: Application) -> laravel::Result<()> {
    let player = User::factory().ranked(1_u32).create().await?;
    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();

    let queries = count_queries();
    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();

    assert_eq!(queries.load(Ordering::SeqCst), 3);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_read_an_account(app: Application) -> laravel::Result<()> {
    app.get(route!(account::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_read_their_own_account(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().credits(500).website_balance(2000_u64).await?;
    give_currency(&player, 0, 30).await?;
    give_currency(&player, 5, 40).await?;
    give_currency(&player, 103, 50).await?;

    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.id", player.id)
        .assert_json_path("data.username", player.username.as_str())
        .assert_json_path("data.motto", "I love Atom hotel")
        .assert_json_path("data.online", false)
        .assert_json_path("data.mail", player.mail.as_deref())
        .assert_json_path(
            "data.balances",
            json!({ "credits": 500, "duckets": 30, "diamonds": 40, "points": 50 }),
        )
        .assert_json_path(
            "data.website_balance",
            json!({ "amount_minor": 2000, "currency": "USD" }),
        )
        .assert_json_path("data.can_change_name", false)
        .assert_json_path("data.can_generate_logo", false)
        .assert_json_path("data.can_manage_tickets", false)
        .assert_json_path("data.referral_code", json!(null))
        .assert_json_path("data.referrals_needed", 5)
        .assert_json_path("data.referrals_total", 0)
        .assert_json_path("data.referral_threshold", 5)
        .assert_json_path("data.referral_reward_amount", 0)
        .assert_json_path("data.two_factor_enabled", false)
        .assert_json_path("data.online_friends", json!([]))
        .assert_json_missing_path("data.password")
        .assert_json_missing_path("data.auth_ticket")
        .assert_json_missing_path("data.two_factor_secret");

    Ok(())
}

#[laravel::test]
async fn account_permission_flags_follow_the_website_permissions(app: Application) -> laravel::Result<()> {
    set_permission("generate_logo", "4").await?;
    set_permission("manage_website_tickets", "4").await?;
    let member = player_with_rank(3).await?;
    let staff = player_with_rank(4).await?;

    app.get(route!(account::show)?)
        .acting_as(&member)
        .await
        .assert_json_path("data.can_generate_logo", false)
        .assert_json_path("data.can_manage_tickets", false);

    app.get(route!(account::show)?)
        .acting_as(&staff)
        .await
        .assert_json_path("data.can_generate_logo", true)
        .assert_json_path("data.can_manage_tickets", true);

    Ok(())
}

#[laravel::test]
async fn account_referrals_show_the_configured_reward_and_progress(app: Application) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let newcomer = User::factory().create().referral_code("7abcdefgh").await?;
    let recruiter = User::factory().create().await?;
    db::table("user_referrals")
        .insert(values! { user_id: recruiter.id, referrals_total: 4 })
        .await?;

    app.get(route!(account::show)?)
        .acting_as(&newcomer)
        .await
        .assert_json_path("data.referral_code", "7abcdefgh")
        .assert_json_path("data.referrals_total", 0)
        .assert_json_path("data.referral_threshold", 3)
        .assert_json_path("data.referral_reward_amount", 10)
        .assert_json_path("data.referrals_needed", 3);

    app.get(route!(account::show)?)
        .acting_as(&recruiter)
        .await
        .assert_json_path("data.referrals_total", 4)
        .assert_json_path("data.referrals_needed", -1);

    Ok(())
}

#[laravel::test]
async fn the_account_lists_only_online_friends_with_their_last_visit(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let online_friend = User::factory().online().create().await?;
    let offline_friend = User::factory().create().await?;
    User::factory().online().create().await?;
    befriend(&player, &online_friend).await?;
    befriend(&player, &offline_friend).await?;
    db::table("users")
        .filter(col("id").eq(online_friend.id))
        .update(values! { last_online: "2027-01-15 08:00:00" })
        .await?;

    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data.online_friends", 1)
        .assert_json_path(
            "data.online_friends.0",
            json!({
                "id": online_friend.id,
                "username": online_friend.username,
                "motto": "I love Atom hotel",
                "look": online_friend.look,
                "online": true,
                "last_online": NOW,
            }),
        );

    Ok(())
}

#[laravel::test]
async fn the_two_factor_setup_needs_a_recent_password_confirmation(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);

    app.get(route!(two_factor_authentication::show)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_status(423)
        .assert_exact_json(json!({
            "code": "password_confirmation_required",
            "message": "Password confirmation required.",
        }));

    app.get(route!(two_factor_authentication::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 10_801))
        .json(json!({}))
        .await
        .assert_status(423);

    for confirmed_at in [NOW, NOW - 10_800] {
        app.get(route!(two_factor_authentication::show)?)
            .acting_as(&player)
            .with_session(confirmed_password_at(confirmed_at))
            .await
            .assert_ok()
            .assert_header_contains("cache-control", "no-store")
            .assert_exact_json(json!({ "data": { "enabled": false, "qr_code": null, "recovery_codes": [] } }));
    }

    Ok(())
}

fn short_password_timeout() -> Application {
    app::testing::configure()
        .with_env("AUTH_PASSWORD_TIMEOUT", "60")
        .create()
}

#[laravel::test(app = short_password_timeout)]
async fn the_password_timeout_comes_from_the_config(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);

    app.get(route!(two_factor_authentication::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 61))
        .json(json!({}))
        .await
        .assert_status(423);
    app.get(route!(two_factor_authentication::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 60))
        .json(json!({}))
        .await
        .assert_ok();

    app.get(route!(password_confirmations::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 60))
        .json(json!({}))
        .await
        .assert_exact_json(json!({ "confirmed": false }));
    app.get(route!(password_confirmations::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 59))
        .json(json!({}))
        .await
        .assert_exact_json(json!({ "confirmed": true }))
        .assert_header("x-retry-after", "59");

    Ok(())
}

#[laravel::test]
async fn guests_cannot_confirm_a_password(app: Application) -> laravel::Result<()> {
    app.post(route!(password_confirmations::store)?)
        .json(json!({ "password": "password" }))
        .await
        .assert_unauthorized();
    app.get(route!(password_confirmations::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_not_confirmed(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for body in [json!({ "password": "wrong" }), json!({ "password": "" }), json!({})] {
        app.post(route!(password_confirmations::store)?)
            .acting_as(&player)
            .json(body)
            .await
            .assert_unprocessable()
            .assert_invalid_messages(&[("password", "The provided password was incorrect.")])
            .assert_session_missing("auth.password_confirmed_at");
    }

    Ok(())
}

#[laravel::test]
async fn password_confirmations_are_throttled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for _ in 0..5 {
        app.post(route!(password_confirmations::store)?)
            .acting_as(&player)
            .json(json!({ "password": "wrong" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(password_confirmations::store)?)
        .acting_as(&player)
        .json(json!({ "password": "password" }))
        .await
        .assert_too_many_requests()
        .assert_session_missing("auth.password_confirmed_at");

    Ok(())
}

const PHP_ARGON2ID: &str =
    "$argon2id$v=19$m=65536,t=4,p=1$ZGIzRlo2eUllLkRvN09QRQ$nOfM0PNzoGlYy4SK0XCt8pGpun6sSmEWWyOUYZV74sA";
const PHP_BCRYPT: &str = "$2y$10$H2RifLjFDxyl7DLo4aqV7OpE54Vi6mHGR54a/Xx9ItbSyXWy/2MwO";

#[laravel::test]
async fn every_stored_password_kind_confirms_and_opens_the_two_factor_settings(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(Timestamp::from_second(NOW)?);

    for (stored, password) in [
        (PHP_ARGON2ID, "Secret123!"),
        (PHP_BCRYPT, "Secret123!"),
        ("Legacy-Pass-1!", "Legacy-Pass-1!"),
    ] {
        let player = User::factory().create().await?;
        db::table("users")
            .filter(col("id").eq(player.id))
            .update(values! { password: stored })
            .await?;
        let player = fresh(&player).await?;

        let confirmed = app
            .post(route!(password_confirmations::store)?)
            .acting_as(&player)
            .json(json!({ "password": password }))
            .await;
        confirmed
            .assert_status(201)
            .assert_session_has("auth.password_confirmed_at", NOW);
        assert_eq!(confirmed.json(), json!(""));
        assert_eq!(fresh(&player).await?.password.as_str(), stored);

        app.get(route!(two_factor_authentication::show)?)
            .acting_as(&player)
            .with_cookies_from(&confirmed)
            .json(json!({}))
            .await
            .assert_ok()
            .assert_json_path("data.enabled", false);
    }

    Ok(())
}

#[laravel::test]
async fn the_confirmation_status_reports_a_recent_confirmation(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);

    app.get(route!(password_confirmations::show)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "confirmed": false }))
        .assert_header_missing("x-retry-after");

    app.get(route!(password_confirmations::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW))
        .json(json!({}))
        .await
        .assert_exact_json(json!({ "confirmed": true }))
        .assert_header_missing("x-retry-after");

    app.get(route!(password_confirmations::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 10_799))
        .json(json!({}))
        .await
        .assert_exact_json(json!({ "confirmed": true }))
        .assert_header("x-retry-after", "10799");

    app.get(route!(password_confirmations::show)?)
        .acting_as(&player)
        .with_session(confirmed_password_at(NOW - 10_800))
        .json(json!({}))
        .await
        .assert_exact_json(json!({ "confirmed": false }))
        .assert_header_missing("x-retry-after");

    Ok(())
}

#[laravel::test]
async fn the_confirmation_status_takes_a_window_in_seconds(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);
    let status = route!(password_confirmations::show)?;

    for (seconds, confirmed) in [
        ("30", false),
        ("61", true),
        ("60.5", true),
        ("abc", true),
        ("1e1", false),
    ] {
        app.get(format!("{status}?seconds={seconds}"))
            .acting_as(&player)
            .with_session(confirmed_password_at(NOW - 60))
            .json(json!({}))
            .await
            .assert_exact_json(json!({ "confirmed": confirmed }));
    }

    Ok(())
}

#[laravel::test]
async fn guests_cannot_reach_the_two_factor_settings(app: Application) -> laravel::Result<()> {
    app.get(route!(two_factor_authentication::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.post(route!(two_factor_authentication::store)?)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_unauthorized();
    app.post(route!(two_factor_confirmations::store)?)
        .json(json!({ "code": "123456" }))
        .await
        .assert_unauthorized();
    app.delete(route!(two_factor_authentication::destroy)?)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn enabling_two_factor_needs_the_current_password(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post(route!(two_factor_authentication::store)?)
        .acting_as(&player)
        .json(json!({ "current_password": "incorrect" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);

    app.post(route!(two_factor_authentication::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);

    assert!(fresh(&player).await?.two_factor_secret.is_none());

    Ok(())
}

#[laravel::test]
async fn enabling_two_factor_stores_a_php_readable_secret_and_recovery_codes(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);

    let response = app
        .post(route!(two_factor_authentication::store)?)
        .acting_as(&player)
        .json(json!({ "current_password": "password" }))
        .await;

    response
        .assert_ok()
        .assert_header_contains("cache-control", "no-store")
        .assert_json_path("data.enabled", false)
        .assert_json_path_where("data.qr_code", |svg: String| {
            svg.starts_with("<svg") && svg.contains("<path")
        })
        .assert_json_count_at("data.recovery_codes", 8)
        .assert_session_has("auth.password_confirmed_at", NOW);

    let stored = fresh(&player).await?;
    let secret = php_crypt::decrypt(stored.two_factor_secret.as_deref().unwrap())?;
    assert_eq!(secret.len(), 16);
    assert!(
        secret
            .chars()
            .all(|c| c.is_ascii_uppercase() || ('2'..='7').contains(&c))
    );
    assert!(stored.two_factor_confirmed_at.is_none());

    let codes: Vec<String> = serde_json::from_str(&php_crypt::decrypt(
        stored.two_factor_recovery_codes.as_deref().unwrap(),
    )?)?;
    assert_eq!(codes.len(), 8);
    for code in &codes {
        let (left, right) = code.split_once('-').unwrap();
        assert!(left.len() == 10 && right.len() == 10);
        assert!(left.chars().chain(right.chars()).all(|c| c.is_ascii_alphanumeric()));
    }
    assert_eq!(response.json()["data"]["recovery_codes"], json!(codes));

    app.post(route!(two_factor_authentication::store)?)
        .acting_as(&stored)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_ok();
    assert_eq!(fresh(&player).await?.two_factor_secret, stored.two_factor_secret);

    Ok(())
}

#[laravel::test]
async fn the_qr_code_holds_the_same_otpauth_link_as_php(_app: Application) -> laravel::Result<()> {
    assert_eq!(
        two_factor::qr_code_url("Atom Hotel", "Jane Doe", "JBSWY3DPEHPK3PXP"),
        "otpauth://totp/Atom%20Hotel:Jane%20Doe?secret=JBSWY3DPEHPK3PXP&issuer=Atom%20Hotel&algorithm=SHA1&digits=6&period=30"
    );

    Ok(())
}

#[laravel::test]
async fn a_valid_code_confirms_two_factor(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);
    app.post(route!(two_factor_authentication::store)?)
        .acting_as(&player)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_ok();
    let enabled = fresh(&player).await?;
    let secret = enabled.two_factor_secret.clone().unwrap();

    app.post(route!(two_factor_confirmations::store)?)
        .acting_as(&enabled)
        .json(json!({ "code": code_for(&secret, NOW)? }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "enabled": true } }));

    let confirmed = fresh(&player).await?;
    assert!(confirmed.has_two_factor());

    app.get(route!(two_factor_authentication::show)?)
        .acting_as(&confirmed)
        .with_session(confirmed_password())
        .await
        .assert_json_path("data.enabled", true)
        .assert_json_path("data.qr_code", json!(null))
        .assert_json_count_at("data.recovery_codes", 8);

    app.get(route!(account::show)?)
        .acting_as(&confirmed)
        .await
        .assert_json_path("data.two_factor_enabled", true);

    Ok(())
}

#[laravel::test]
async fn invalid_confirmation_codes_are_rejected(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);

    app.post(route!(two_factor_confirmations::store)?)
        .acting_as(&player)
        .json(json!({ "code": "123456" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("code", "The provided two factor authentication code was invalid.")]);

    app.post(route!(two_factor_authentication::store)?)
        .acting_as(&player)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_ok();
    let enabled = fresh(&player).await?;
    let secret = enabled.two_factor_secret.clone().unwrap();

    for code in [json!(""), json!("12345"), json!(null)] {
        app.post(route!(two_factor_confirmations::store)?)
            .acting_as(&enabled)
            .json(json!({ "code": code }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["code"]);
    }

    app.post(route!(two_factor_confirmations::store)?)
        .acting_as(&enabled)
        .json(json!({ "code": code_for(&secret, NOW - 600)? }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["code"]);

    assert!(fresh(&player).await?.two_factor_confirmed_at.is_none());

    Ok(())
}

#[laravel::test]
async fn two_factor_settings_are_throttled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.post(route!(two_factor_authentication::store)?)
        .acting_as(&player)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_ok();

    for _ in 0..5 {
        app.post(route!(two_factor_confirmations::store)?)
            .acting_as(&player)
            .json(json!({ "code": "000000" }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(two_factor_confirmations::store)?)
        .acting_as(&player)
        .json(json!({ "code": "000000" }))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn disabling_two_factor_needs_the_current_password(app: Application) -> laravel::Result<()> {
    let secret = php_crypt::encrypt("JBSWY3DPEHPK3PXP")?;
    let codes = php_crypt::encrypt("[]")?;
    let player = User::factory().two_factor(secret, codes).create().await?;

    app.delete(route!(two_factor_authentication::destroy)?)
        .acting_as(&player)
        .json(json!({ "current_password": "incorrect" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);
    assert!(fresh(&player).await?.has_two_factor());

    app.delete(route!(two_factor_authentication::destroy)?)
        .acting_as(&player)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_no_content();

    let stored = fresh(&player).await?;
    assert!(stored.two_factor_secret.is_none());
    assert!(stored.two_factor_recovery_codes.is_none());
    assert!(stored.two_factor_confirmed_at.is_none());

    Ok(())
}

async fn give_referrals(player: &User, total: u64) -> laravel::Result<()> {
    db::table("user_referrals")
        .insert(values! { user_id: player.id, referrals_total: total })
        .await?;

    Ok(())
}

async fn referrals_of(player: &User) -> laravel::Result<Option<u64>> {
    db::table("user_referrals")
        .filter(col("user_id").eq(player.id))
        .value("referrals_total")
        .await
}

#[laravel::test]
async fn guests_cannot_change_an_account(app: Application) -> laravel::Result<()> {
    app.put(route!(account::update)?)
        .json(json!({ "mail": "new@example.com" }))
        .await
        .assert_unauthorized();
    app.put(route!(account_passwords::update)?)
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.get(route!(account_sessions::index)?)
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.post(route!(referral_claims::store)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn an_offline_player_updates_their_motto(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Updated by API" }))
        .await
        .assert_no_content();
    assert_eq!(fresh(&player).await?.motto.as_deref(), Some("Updated by API"));

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": null }))
        .await
        .assert_no_content();
    assert_eq!(fresh(&player).await?.motto.as_deref(), Some(""));

    Ok(())
}

#[laravel::test]
async fn changing_the_mail_needs_the_current_password(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": "changed@example.com", "motto": "Changed" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": "changed@example.com", "motto": "Changed", "current_password": "wrong" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("current_password", "It seems like your current password is wrong.")]);
    assert_eq!(fresh(&player).await?.mail, player.mail);

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": "changed@example.com", "motto": "Changed", "current_password": "password" }))
        .await
        .assert_no_content();
    assert_eq!(fresh(&player).await?.mail.as_deref(), Some("changed@example.com"));

    Ok(())
}

#[laravel::test]
async fn account_changes_are_validated(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let other = User::factory().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "motto": "No mail" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["mail"]);

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": "not-an-email", "current_password": "password" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["mail"]);

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": other.mail, "current_password": "password" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["mail"]);

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "x".repeat(51) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["motto"]);

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "username": other.username }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["username"]);

    Ok(())
}

#[laravel::test]
async fn the_wordfilter_blocks_account_text(app: Application) -> laravel::Result<()> {
    set_setting("website_wordfilter_enabled", "1").await?;
    set_setting("hotel_name", "Atom").await?;
    db::table("website_wordfilter")
        .insert(values! { word: "bobba" })
        .await?;
    let player = User::factory().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "I like BOBBA" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("motto", "You entered something that is not allowed on Atom")]);

    Ok(())
}

#[laravel::test]
async fn plus_never_grants_a_rename(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "username": player.username }))
        .await
        .assert_no_content();

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "username": "FreshName" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("username", "You are not allowed to change your username")]);
    assert_eq!(fresh(&player).await?.username, player.username);

    Ok(())
}

#[laravel::test]
async fn an_online_player_cannot_change_their_account(app: Application) -> laravel::Result<()> {
    let player = User::factory().online().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Should not stick" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("account", "You must be offline to change your account settings")]);
    assert_eq!(fresh(&player).await?.motto.as_deref(), Some("I love Atom hotel"));

    Ok(())
}

#[laravel::test]
async fn without_the_emulator_an_offline_player_changes_only_the_database(app: Application) -> laravel::Result<()> {
    let rcon = app.resolve::<RconClient>().await;
    let player = User::factory().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Saved offline" }))
        .await
        .assert_no_content();

    assert_eq!(fresh(&player).await?.motto.as_deref(), Some("Saved offline"));
    rcon.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn without_the_emulator_an_online_player_changes_nothing(app: Application) -> laravel::Result<()> {
    for rcon in [RconClient::fake(), RconClient::fake().connected().unreachable()] {
        let rcon = app.swap(rcon);
        let player = User::factory().online().create().await?;

        app.put(route!(account::update)?)
            .acting_as(&player)
            .json(json!({ "mail": "changed@example.com", "motto": "Not saved", "current_password": "password" }))
            .await
            .assert_unprocessable()
            .assert_invalid_messages(&[("account", "You must be offline to change your account settings")]);

        let stored = fresh(&player).await?;
        assert_eq!(stored.motto.as_deref(), Some("I love Atom hotel"));
        assert_eq!(stored.mail, player.mail);
        rcon.assert_nothing_sent();
    }

    Ok(())
}

#[laravel::test]
async fn a_connected_emulator_reloads_the_new_motto_for_online_and_offline_players(
    app: Application,
) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake().connected());
    let online = User::factory().online().create().await?;
    let offline = User::factory().create().await?;

    for player in [&online, &offline] {
        app.put(route!(account::update)?)
            .acting_as(player)
            .json(json!({ "mail": player.mail, "motto": "Live motto" }))
            .await
            .assert_no_content();

        assert_eq!(fresh(player).await?.motto.as_deref(), Some("Live motto"));
        rcon.assert_sent("reload_user_motto", &[&player.id.to_string()]);
    }
    assert_eq!(rcon.sent().len(), 2);

    Ok(())
}

#[laravel::test]
async fn an_unchanged_motto_is_not_reloaded(app: Application) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake().connected());
    let player = User::factory().online().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({
            "mail": "changed@example.com",
            "motto": "I love Atom hotel",
            "current_password": "password",
        }))
        .await
        .assert_no_content();

    assert_eq!(fresh(&player).await?.mail.as_deref(), Some("changed@example.com"));
    rcon.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_motto_is_saved_and_reloaded_before_a_rename_is_refused(app: Application) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake().connected());
    let player = User::factory().online().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Renamed?", "username": "FreshName" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("username", "You are not allowed to change your username")]);

    let stored = fresh(&player).await?;
    assert_eq!(stored.motto.as_deref(), Some("Renamed?"));
    assert_eq!(stored.username, player.username);
    rcon.assert_sent("reload_user_motto", &[&player.id.to_string()]);

    Ok(())
}

#[laravel::test]
async fn a_rejected_motto_reload_keeps_the_saved_motto_and_reports_the_integration(
    app: Application,
) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake().connected().rejecting("User not found"));
    let player = User::factory().online().create().await?;

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Saved first", "username": "FreshName" }))
        .await
        .assert_status(503)
        .assert_exact_json(json!({
            "code": "integration_unavailable",
            "message": "The integration could not complete this request.",
        }));

    assert_eq!(fresh(&player).await?.motto.as_deref(), Some("Saved first"));
    rcon.assert_sent("reload_user_motto", &[&player.id.to_string()]);

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn an_enabled_recaptcha_guards_account_changes(app: Application) -> laravel::Result<()> {
    set_setting("google_recaptcha_enabled", "1").await?;
    let player = User::factory().create().await?;
    let http = client::fake()
        .with("www.google.com/recaptcha/api/siteverify", json!({ "success": true }))
        .prevent_stray_requests();

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Hi" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("g-recaptcha-response", "The Google recaptcha must be completed")]);
    http.assert_nothing_sent();

    app.put(route!(account::update)?)
        .acting_as(&player)
        .json(json!({ "mail": player.mail, "motto": "Hi", "g-recaptcha-response": "verified-token" }))
        .await
        .assert_no_content();
    http.assert_sent(|request| {
        request.url() == "https://www.google.com/recaptcha/api/siteverify"
            && request.data()["response"] == "verified-token"
            && request.data()["remoteip"] == "127.0.0.1"
    });

    Ok(())
}

#[laravel::test]
async fn players_change_their_password_with_the_current_one(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    db::table("users")
        .filter(col("id").eq(player.id))
        .update(values! { auth_ticket: "old-ticket", website_remember_token: "old-token" })
        .await?;
    db::table("user_sessions")
        .insert(values! { id: "a".repeat(32), user_id: player.id })
        .await?;

    app.put(route!(account_passwords::update)?)
        .acting_as(&player)
        .json(json!({
            "current_password": "password",
            "password": "N3wSecret!pass",
            "password_confirmation": "N3wSecret!pass",
        }))
        .await
        .assert_no_content()
        .assert_authenticated_as(&player);

    let stored = fresh(&player).await?;
    assert!(is_new_hash_of(stored.password.as_str(), "N3wSecret!pass").await);
    assert!(stored.auth_ticket.is_none());
    app.assert_database_missing(
        "users",
        json!({ "id": player.id, "website_remember_token": "old-token" }),
    )
    .await;
    app.assert_database_has("users", json!({ "id": player.id, "credential_generation": 1 }))
        .await;
    app.assert_database_missing("user_sessions", json!({ "user_id": player.id, "revoked_at": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_password_change_logs_out_the_other_devices(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let other_device = app
        .post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await;
    let this_device = app
        .post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await;

    app.get(route!(account::show)?)
        .with_cookies_from(&other_device)
        .json(json!({}))
        .await
        .assert_ok();

    let changed = app
        .put(route!(account_passwords::update)?)
        .with_cookies_from(&this_device)
        .json(json!({
            "current_password": "password",
            "password": "N3wSecret!pass",
            "password_confirmation": "N3wSecret!pass",
        }))
        .await;
    changed.assert_no_content();

    app.get(route!(account::show)?)
        .with_cookies_from(&changed)
        .json(json!({}))
        .await
        .assert_ok();
    app.get(route!(account::show)?)
        .with_cookies_from(&other_device)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_password_change_is_validated(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.put(route!(account_passwords::update)?)
        .acting_as(&player)
        .json(json!({ "password": "N3wSecret!pass", "password_confirmation": "N3wSecret!pass" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);

    app.put(route!(account_passwords::update)?)
        .acting_as(&player)
        .json(json!({
            "current_password": "not-my-password",
            "password": "N3wSecret!pass",
            "password_confirmation": "N3wSecret!pass",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["current_password"]);

    for weak in [
        "password",
        "Sh0rt!pass",
        "nouppercase1!",
        "NoNumbers!pass",
        "NoSymbols1pass",
    ] {
        app.put(route!(account_passwords::update)?)
            .acting_as(&player)
            .json(json!({ "current_password": "password", "password": weak, "password_confirmation": weak }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["password"]);
    }

    app.put(route!(account_passwords::update)?)
        .acting_as(&player)
        .json(json!({
            "current_password": "password",
            "password": "N3wSecret!pass",
            "password_confirmation": "Different!pass1",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["password"]);

    assert!(passwords::matches(fresh(&player).await?.password.as_str(), "password").await);

    Ok(())
}

#[laravel::test]
async fn a_plain_text_current_password_still_counts(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    db::table("users")
        .filter(col("id").eq(player.id))
        .update(values! { password: "Legacy-Pass-1!" })
        .await?;
    let player = fresh(&player).await?;

    app.put(route!(account_passwords::update)?)
        .acting_as(&player)
        .json(json!({
            "current_password": "Legacy-Pass-1!",
            "password": "N3wSecret!pass",
            "password_confirmation": "N3wSecret!pass",
        }))
        .await
        .assert_no_content();

    assert!(is_new_hash_of(fresh(&player).await?.password.as_str(), "N3wSecret!pass").await);

    Ok(())
}

#[laravel::test]
async fn the_session_list_shows_the_current_device(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.travel_to(Timestamp::from_second(NOW)?);

    app.get(route!(account_sessions::index)?)
        .acting_as(&player)
        .header(
            "user-agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
        )
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": [{
            "agent": { "is_desktop": true, "platform": "Windows", "browser": "Chrome" },
            "ip_address": "127.0.0.1",
            "is_current_device": true,
            "last_active": "2027-01-15T08:00:00+00:00",
        }] }));

    app.get(route!(account_sessions::index)?)
        .acting_as(&player)
        .header(
            "user-agent",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1",
        )
        .await
        .assert_json_path("data.0.agent", json!({ "is_desktop": false, "platform": "iOS", "browser": "Safari" }));

    app.get(route!(account_sessions::index)?)
        .acting_as(&player)
        .await
        .assert_json_path(
            "data.0.agent",
            json!({ "is_desktop": true, "platform": false, "browser": false }),
        );

    Ok(())
}

#[laravel::test]
async fn a_player_with_enough_referrals_claims_the_reward(app: Application) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let player = User::factory().create().await?;
    give_referrals(&player, 4).await?;

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_no_content();

    assert_eq!(referrals_of(&player).await?, Some(1));
    app.assert_database_has(
        "user_currencies",
        json!({ "user_id": player.id, "type": 5, "amount": 10 }),
    )
    .await;
    app.assert_database_has(
        "claimed_referral_logs",
        json!({ "user_id": player.id, "ip_address": "127.0.0.1" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_referral_reward_needs_enough_referrals_and_cannot_be_replayed(app: Application) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let newcomer = User::factory().create().await?;
    let player = User::factory().create().await?;
    give_referrals(&player, 3).await?;

    app.post(route!(referral_claims::store)?)
        .acting_as(&newcomer)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("referrals", "You do not have enough referrals to claim your reward")]);

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_no_content();
    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["referrals"]);

    assert_eq!(referrals_of(&player).await?, Some(0));
    app.assert_database_count("claimed_referral_logs", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_referral_reward_is_off_without_settings(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    give_referrals(&player, 10).await?;

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["referrals"]);
    assert_eq!(referrals_of(&player).await?, Some(10));

    Ok(())
}

#[laravel::test]
async fn an_online_player_cannot_claim_without_rcon(app: Application) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let player = User::factory().online().create().await?;
    give_referrals(&player, 4).await?;

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_status(503)
        .assert_exact_json(json!({
            "code": "integration_unavailable",
            "message": "The integration could not complete this request.",
        }));

    assert_eq!(referrals_of(&player).await?, Some(4));
    app.assert_database_empty("claimed_referral_logs").await;
    app.assert_database_missing("user_currencies", json!({ "user_id": player.id, "type": 5 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn without_the_emulator_an_offline_player_gets_the_reward_in_the_database(
    app: Application,
) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    for rcon in [RconClient::fake(), RconClient::fake().connected().unreachable()] {
        let rcon = app.swap(rcon);
        let player = User::factory().create().await?;
        give_referrals(&player, 4).await?;

        app.post(route!(referral_claims::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_no_content();

        assert_eq!(referrals_of(&player).await?, Some(1));
        app.assert_database_has(
            "user_currencies",
            json!({ "user_id": player.id, "type": 5, "amount": 10 }),
        )
        .await;
        rcon.assert_nothing_sent();
    }

    Ok(())
}

#[laravel::test]
async fn an_unreachable_emulator_refuses_an_online_claim(app: Application) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let rcon = app.swap(RconClient::fake().connected().unreachable());
    let player = User::factory().online().create().await?;
    give_referrals(&player, 4).await?;

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_status(503)
        .assert_json_path("code", "integration_unavailable");

    assert_eq!(referrals_of(&player).await?, Some(4));
    app.assert_database_empty("claimed_referral_logs").await;
    rcon.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_connected_emulator_grants_the_reward_live_to_online_and_offline_players(
    app: Application,
) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let rcon = app.swap(RconClient::fake().connected());
    let online = User::factory().online().create().await?;
    let offline = User::factory().create().await?;

    for player in [&online, &offline] {
        give_referrals(player, 4).await?;

        app.post(route!(referral_claims::store)?)
            .acting_as(player)
            .json(json!({}))
            .await
            .assert_no_content();

        assert_eq!(referrals_of(player).await?, Some(1));
        app.assert_database_has(
            "claimed_referral_logs",
            json!({ "user_id": player.id, "ip_address": "127.0.0.1" }),
        )
        .await;
        app.assert_database_missing("user_currencies", json!({ "user_id": player.id, "type": 5 }))
            .await;
        rcon.assert_sent("give_user_currency", &[&player.id.to_string(), "diamonds", "10"]);
    }
    assert_eq!(rcon.sent().len(), 2);

    Ok(())
}

#[laravel::test]
async fn a_rejected_reward_grant_is_reported_after_the_claim_is_saved(app: Application) -> laravel::Result<()> {
    set_setting("referrals_needed", "3").await?;
    set_setting("referral_reward_amount", "10").await?;
    let rcon = app.swap(RconClient::fake().connected().rejecting("User not found"));
    let player = User::factory().online().create().await?;
    give_referrals(&player, 4).await?;

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_status(503)
        .assert_exact_json(json!({
            "code": "integration_unavailable",
            "message": "The integration could not complete this request.",
        }));

    rcon.assert_sent("give_user_currency", &[&player.id.to_string(), "diamonds", "10"]);
    assert_eq!(referrals_of(&player).await?, Some(1));
    app.assert_database_count("claimed_referral_logs", 1).await;
    app.assert_database_missing("user_currencies", json!({ "user_id": player.id, "type": 5 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn referral_claims_are_throttled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for _ in 0..5 {
        app.post(route!(referral_claims::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }

    app.post(route!(referral_claims::store)?)
        .acting_as(&player)
        .json(json!({}))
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

#[laravel::test(app = app_with_captcha_keys)]
async fn an_enabled_turnstile_guards_confirming_two_factor(app: Application) -> laravel::Result<()> {
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    let http = client::fake().prevent_stray_requests();
    let player = User::factory().create().await?;

    app.post(route!(two_factor_confirmations::store)?)
        .acting_as(&player)
        .json(json!({ "code": "123456" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["cf-turnstile-response"]);
    http.assert_nothing_sent();

    Ok(())
}

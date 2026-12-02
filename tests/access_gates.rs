use app::http::handlers::{account, ban, bootstrap, sessions, status};
use app::models::{Ban, Role, Setting, Settings, User, UserRole};
use app::support::permissions;
use laravel::db::{self, col, values};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;
use laravel::time::civil::DateTime;

#[laravel::test]
async fn players_without_a_ban_read_no_ban(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().user(&User::factory().create().await?).create().await?;

    app.get(route!(ban::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store, private")
        .assert_exact_json(json!({ "data": null }));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_read_an_account_ban_through_the_query_string(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().user(&player).create().await?;
    Ban::factory().ip("127.0.0.1").create().await?;

    app.get(route!(ban::show, user_id = player.id, ip = "127.0.0.1")?)
        .with_ip([127, 0, 0, 2])
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": null }));

    Ok(())
}

#[laravel::test]
async fn banned_players_read_their_account_ban_during_maintenance(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let account_ban = Ban::factory()
        .user(&player)
        .create()
        .reason("Account restriction")
        .await?;
    set_setting("maintenance_enabled", "1").await?;

    app.get(route!(ban::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store, private")
        .assert_exact_json(json!({ "data": {
            "type": "user",
            "ban_reason": "Account restriction",
            "ban_expire": expiry(&account_ban),
        }}));

    Ok(())
}

#[laravel::test]
async fn an_ip_ban_comes_before_an_account_ban(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory()
        .user(&player)
        .create()
        .reason("Account restriction")
        .await?;
    let address_ban = Ban::factory()
        .ip("127.0.0.1")
        .create()
        .reason("Address restriction")
        .await?;

    app.get(route!(ban::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.type", "ip")
        .assert_json_path("data.ban_reason", "Address restriction");

    app.get(route!(ban::show)?)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": {
            "type": "ip",
            "ban_reason": "Address restriction",
            "ban_expire": expiry(&address_ban),
        }}));

    Ok(())
}

#[laravel::test]
async fn expired_bans_are_not_shown(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().user(&player).expired().create().await?;
    Ban::factory().ip("127.0.0.1").expired().create().await?;

    app.get(route!(ban::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": null }));

    Ok(())
}

#[laravel::test]
async fn maintenance_blocks_guests_on_public_routes_and_players(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "1").await?;
    let player = User::factory().ranked(1).create().await?;

    app.get(route!(status::show)?).await.assert_ok();
    app.get(route!(app::http::handlers::articles::index)?)
        .json(json!({}))
        .await
        .assert_status(503)
        .assert_exact_json(json!({ "code": "maintenance", "message": "The hotel is under maintenance." }));

    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_status(503)
        .assert_json_path("code", "maintenance");

    Ok(())
}

#[laravel::test]
async fn staff_above_the_maintenance_rank_pass_maintenance(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "1").await?;
    set_setting("min_maintenance_login_rank", "6").await?;
    let staff = User::factory().ranked(6).create().await?;
    let moderator = User::factory().ranked(5).create().await?;

    app.get(route!(account::show)?).acting_as(&staff).await.assert_ok();
    app.get(route!(account::show)?)
        .acting_as(&moderator)
        .await
        .assert_status(503);

    Ok(())
}

#[laravel::test]
async fn the_maintenance_rank_defaults_to_five(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "1").await?;
    set_setting("min_maintenance_login_rank", "").await?;
    let staff = User::factory().ranked(5).create().await?;
    let helper = User::factory().ranked(4).create().await?;

    app.get(route!(account::show)?).acting_as(&staff).await.assert_ok();
    app.get(route!(account::show)?)
        .acting_as(&helper)
        .await
        .assert_status(503);

    Ok(())
}

#[laravel::test]
async fn the_open_hotel_lets_everyone_through(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "0").await?;
    let player = User::factory().create().await?;

    app.get(route!(account::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn public_platform_routes_stay_open_during_maintenance(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "1").await?;
    let player = User::factory().create().await?;

    app.get(route!(bootstrap::show)?).await.assert_ok();
    app.get(route!(status::show)?).await.assert_ok();
    app.get(route!(ban::show)?).await.assert_ok();
    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .await
        .assert_ok()
        .assert_authenticated_as(&player);

    Ok(())
}

#[laravel::test]
async fn account_bans_block_the_player(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().user(&player).create().await?;

    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_forbidden()
        .assert_exact_json(json!({
            "code": "account_banned",
            "message": "This account or address is banned.",
        }));

    Ok(())
}

#[laravel::test]
async fn ip_bans_block_guests_before_login(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().ip("203.0.113.7").create().await?;

    app.get(route!(app::http::handlers::articles::index)?)
        .json(json!({}))
        .with_ip([203, 0, 113, 7])
        .await
        .assert_forbidden()
        .assert_json_path("code", "account_banned");

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .with_ip([203, 0, 113, 7])
        .await
        .assert_forbidden()
        .assert_guest();

    app.post(route!(sessions::store)?)
        .json(json!({ "username": player.username, "password": "password" }))
        .with_ip([203, 0, 113, 8])
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn expired_bans_do_not_block_the_player(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().user(&player).expired().create().await?;

    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn ban_verdicts_are_cached_for_45_seconds(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    app.freeze_time();
    let checked_at = laravel::now();

    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();

    Ban::factory().user(&player).create().await?;
    app.travel_to(checked_at.plus(44.seconds()));
    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();

    app.travel_to(checked_at.plus(46.seconds()));
    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn staff_without_two_factor_must_configure_it(app: Application) -> laravel::Result<()> {
    set_setting("force_staff_2fa", "1").await?;
    set_setting("min_staff_rank", "4").await?;
    let staff = User::factory().ranked(4).create().await?;

    app.get(route!(account::show)?)
        .acting_as(&staff)
        .await
        .assert_forbidden()
        .assert_exact_json(json!({
            "code": "two_factor_required",
            "message": "Two-factor authentication must be configured.",
        }));

    Ok(())
}

#[laravel::test]
async fn players_staff_with_two_factor_and_guests_pass_the_two_factor_rule(app: Application) -> laravel::Result<()> {
    set_setting("force_staff_2fa", "1").await?;
    set_setting("min_staff_rank", "4").await?;
    let player = User::factory().ranked(3).create().await?;
    let staff = User::factory().two_factor("secret", "codes").ranked(7).create().await?;

    app.get(route!(account::show)?).acting_as(&player).await.assert_ok();
    app.get(route!(account::show)?).acting_as(&staff).await.assert_ok();
    app.get(route!(account::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn the_two_factor_rule_is_off_by_default(app: Application) -> laravel::Result<()> {
    set_setting("min_staff_rank", "4").await?;
    let staff = User::factory().ranked(7).create().await?;

    app.get(route!(account::show)?).acting_as(&staff).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn settings_are_cached_until_they_are_forgotten_or_expire(app: Application) -> laravel::Result<()> {
    set_setting("hotel_name", "Before").await?;
    assert_eq!(Settings::load().await?.get("hotel_name"), Some("Before"));

    rename_hotel("After").await?;
    assert_eq!(Settings::load().await?.get("hotel_name"), Some("Before"));

    Settings::forget().await?;
    assert_eq!(Settings::load().await?.get("hotel_name"), Some("After"));

    rename_hotel("Later").await?;
    app.travel(61.seconds());
    assert_eq!(Settings::load().await?.get("hotel_name"), Some("Later"));

    Ok(())
}

#[laravel::test]
async fn permissions_are_cached_until_they_are_forgotten(_app: Application) -> laravel::Result<()> {
    let staff = User::factory().ranked(4).create().await?;
    db::table("website_permissions")
        .insert(values! { permission: "generate_logo", min_rank: "4" })
        .await?;
    db::table("website_housekeeping_permissions")
        .insert(values! { permission: "can_access_housekeeping", min_rank: 4 })
        .await?;
    assert!(permissions::allows(&staff, "generate_logo").await?);
    assert!(permissions::allows_in_housekeeping(&staff, "can_access_housekeeping").await?);

    db::table("website_permissions")
        .update(values! { min_rank: "5" })
        .await?;
    db::table("website_housekeeping_permissions")
        .update(values! { min_rank: 5 })
        .await?;
    assert!(permissions::allows(&staff, "generate_logo").await?);
    assert!(permissions::allows_in_housekeeping(&staff, "can_access_housekeeping").await?);

    permissions::forget().await?;
    assert!(!permissions::allows(&staff, "generate_logo").await?);
    assert!(!permissions::allows_in_housekeeping(&staff, "can_access_housekeeping").await?);
    assert!(!permissions::allows(&staff, "unknown_permission").await?);

    Ok(())
}

#[laravel::test]
async fn an_expired_role_no_longer_gives_its_rank(_app: Application) -> laravel::Result<()> {
    db::table("website_permissions")
        .insert(values! { permission: "generate_logo", min_rank: "5" })
        .await?;
    let moderator = create!(Role::factory() { security_level: 5 }).await?;
    let current = User::factory().create().await?;
    let former = create!(User::factory() { rank: 5 }).await?;
    moderator.users().attach(&current).await?;
    moderator
        .users()
        .attach((
            &former,
            joined!(UserRole {
                expires_at: "2020-01-01T00:00:00".parse::<DateTime>()?
            }),
        ))
        .await?;

    assert_eq!(current.current_rank().await?, 5);
    assert!(permissions::allows(&current, "generate_logo").await?);
    assert_eq!(former.current_rank().await?, 1);
    assert!(!permissions::allows(&former, "generate_logo").await?);

    Ok(())
}

#[laravel::test]
async fn guests_are_asked_to_log_in_before_any_other_check(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "1").await?;
    Ban::factory().ip("127.0.0.1").create().await?;

    for path in [
        "/api/v1/me",
        "/api/v1/me/sessions",
        "/api/v1/staff",
        "/api/v1/shop",
        "/api/v1/home-shop",
        "/api/v1/support/tickets",
        "/api/v1/badges",
    ] {
        app.get(path)
            .json(json!({}))
            .await
            .assert_unauthorized()
            .assert_json_path("code", "unauthenticated");
    }

    Ok(())
}

fn expiry(ban: &Ban) -> i64 {
    ban.expire.expect("bans in tests expire").as_second()
}

async fn rename_hotel(name: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .filter(col("key").eq("hotel_name"))
        .update(values! { value: name })
        .await?;

    Ok(())
}

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .filter(col("key").eq(key))
        .delete()
        .await?;
    create!(Setting::factory() { key: key, value: value }).await?;

    Settings::forget().await
}

#[laravel::test(app = behind_a_proxy)]
async fn trusted_proxies_pass_on_the_address_of_the_visitor(app: Application) -> laravel::Result<()> {
    Ban::factory().ip("203.0.113.7").create().await?;

    app.get(route!(app::http::handlers::articles::index)?)
        .json(json!({}))
        .with_ip([10, 0, 0, 5])
        .header("x-forwarded-for", "203.0.113.7")
        .await
        .assert_forbidden()
        .assert_json_path("code", "account_banned");

    Ok(())
}

#[laravel::test]
async fn unknown_proxies_cannot_name_another_address(app: Application) -> laravel::Result<()> {
    Ban::factory().ip("203.0.113.7").create().await?;

    app.get(route!(app::http::handlers::articles::index)?)
        .json(json!({}))
        .with_ip([10, 0, 0, 5])
        .header("x-forwarded-for", "203.0.113.7")
        .await
        .assert_ok();

    Ok(())
}

fn behind_a_proxy() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "10.0.0.0/8, 127.0.0.1")
        .create()
}

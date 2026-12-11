use app::http::handlers::{bootstrap, status};
use app::models::{Setting, User, WebsiteMaintenanceTask};
use app::support::permissions;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_hotel_without_a_viewer(app: Application) -> laravel::Result<()> {
    install_hotel().await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.emulator", "plus")
        .assert_json_path("data.mode", "headless")
        .assert_json_path("data.installed", true)
        .assert_json_path("data.registration.enabled", true)
        .assert_json_path("data.viewer", json!(null));

    Ok(())
}

#[laravel::test]
async fn players_see_themselves_as_the_viewer(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get(route!(bootstrap::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.viewer.id", player.id)
        .assert_json_path("data.viewer.username", player.username.as_str())
        .assert_json_path("data.viewer.two_factor_enabled", false)
        .assert_json_path("data.viewer.requires_two_factor", false)
        .assert_json_missing_path("data.viewer.mail");

    Ok(())
}

#[laravel::test]
async fn the_online_count_only_counts_players_in_the_hotel(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    User::factory().online().count(2).create().await?;
    User::factory().create().await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.online_count", 2);

    Ok(())
}

#[laravel::test]
async fn public_settings_are_shown_without_private_ones(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("rcon_ip", "private-secret").await?;
    set_setting("tinymce_api_key", "public-editor-key").await?;
    set_setting("discord_widget_id", "123456789012345678").await?;
    set_setting("discord_invitation_link", "https://discord.gg/atom").await?;
    set_setting("hotel_name", "Habbo Atom").await?;
    set_setting("hotel_description", "A friendly hotel").await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.tinymce_api_key", "public-editor-key")
        .assert_json_path("data.discord_widget_id", "123456789012345678")
        .assert_json_path("data.discord_url", "https://discord.gg/atom")
        .assert_json_path("data.hotel_name", "Habbo Atom")
        .assert_json_path("data.hotel_description", "A friendly hotel")
        .assert_dont_see("private-secret");

    Ok(())
}

#[laravel::test]
async fn missing_settings_fall_back_to_defaults(app: Application) -> laravel::Result<()> {
    install_hotel().await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.hotel_name", app.config().app.name.as_str())
        .assert_json_path("data.hotel_description", "")
        .assert_json_path("data.discord_url", json!(null))
        .assert_json_path("data.tinymce_api_key", json!(null))
        .assert_json_path("data.maintenance", false)
        .assert_json_path("data.assets.avatar", json!(null))
        .assert_json_path_where("data.assets.logo", |logo: String| {
            logo.ends_with("/assets/images/logo.png")
        })
        .assert_json_path_where("data.assets.badge", |badge: String| {
            badge.ends_with("/client/flash/c_images/album1584")
        })
        .assert_json_path_where("data.housekeeping_url", |url: String| url.ends_with("/housekeeping"))
        .assert_json_path("data.captcha.recaptcha_enabled", false)
        .assert_json_path("data.captcha.recaptcha_site_key", json!(null))
        .assert_json_path("data.captcha.turnstile_enabled", false)
        .assert_json_path("data.captcha.turnstile_site_key", json!(null))
        .assert_json_path("data.currency", "USD")
        .assert_json_path("data.features", json!(["rare-values"]))
        .assert_json_path("data.latest_photos", json!([]))
        .assert_json_path_where("data.reactions", |reactions: Vec<String>| {
            reactions.len() == 29 && reactions.first().is_some_and(|first| first == "bad")
        })
        .assert_json_path_where("data.operations", |operations: Vec<String>| {
            operations.len() == 16 && operations.iter().any(|operation| operation == "nitro")
        });

    Ok(())
}

#[laravel::test]
async fn an_unfinished_installation_hides_hotel_data(app: Application) -> laravel::Result<()> {
    User::factory().online().create().await?;
    db::table("website_languages")
        .insert(values! { country_code: "da", language: "Dansk" })
        .await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.installed", false)
        .assert_json_path("data.online_count", 0)
        .assert_json_path("data.locales", json!([]));

    Ok(())
}

#[laravel::test]
async fn installed_hotels_list_their_languages(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    db::table("website_languages")
        .insert(values! { country_code: "da", language: "Dansk" })
        .await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.locales", json!([{ "name": "Dansk", "locale": "da" }]));

    Ok(())
}

#[laravel::test]
async fn navigation_flags_follow_the_website_permissions(app: Application) -> laravel::Result<()> {
    grant_permission("website_permissions", "housekeeping_access", "4").await?;
    grant_permission("website_permissions", "generate_logo", "4").await?;
    grant_permission("website_housekeeping_permissions", "can_access_housekeeping", "1").await?;
    set_setting("force_staff_2fa", "1").await?;
    set_setting("min_staff_rank", "4").await?;

    for (rank, expected) in [(3, false), (4, true)] {
        let player = User::factory().ranked(rank).create().await?;

        app.get(route!(bootstrap::show)?)
            .acting_as(&player)
            .await
            .assert_ok()
            .assert_json_path("data.viewer.can_show_housekeeping_link", expected)
            .assert_json_path("data.viewer.can_generate_logo", expected)
            .assert_json_path("data.viewer.can_access_housekeeping", true)
            .assert_json_path("data.viewer.requires_two_factor", expected);
    }

    Ok(())
}

#[laravel::test]
async fn staff_with_two_factor_are_not_asked_to_enable_it(app: Application) -> laravel::Result<()> {
    set_setting("force_staff_2fa", "1").await?;
    set_setting("min_staff_rank", "4").await?;
    let staff = User::factory().two_factor("secret", "codes").ranked(7).create().await?;

    app.get(route!(bootstrap::show)?)
        .acting_as(&staff)
        .await
        .assert_ok()
        .assert_json_path("data.viewer.two_factor_enabled", true)
        .assert_json_path("data.viewer.requires_two_factor", false);

    Ok(())
}

#[laravel::test(app = configured_hotel)]
async fn theme_artwork_and_switches_come_from_settings(app: Application) -> laravel::Result<()> {
    set_setting("cms_header", "/storage/custom-header.png").await?;
    set_setting("cms_me_backdrop", "https://images.example.com/backdrop.png").await?;
    set_setting("avatar_imager", "https://imager.example.com/").await?;
    set_setting("cms_color_mode", "dark").await?;
    set_setting("enable_client_buttons", "1").await?;
    set_setting("google_recaptcha_enabled", "1").await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    set_setting("disable_registration", "1").await?;
    set_setting("requires_beta_code", "1").await?;
    set_setting("maintenance_enabled", "1").await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path_where("data.assets.header", |header: String| {
            header.starts_with("http") && header.ends_with("/storage/custom-header.png")
        })
        .assert_json_path("data.assets.me_backdrop", "https://images.example.com/backdrop.png")
        .assert_json_path("data.assets.avatar", "https://imager.example.com/")
        .assert_json_path("data.color_mode", "dark")
        .assert_json_path("data.clients.buttons_enabled", true)
        .assert_json_path("data.captcha.recaptcha_enabled", true)
        .assert_json_path("data.captcha.turnstile_enabled", true)
        .assert_json_path("data.registration.enabled", false)
        .assert_json_path("data.registration.requires_beta_code", true)
        .assert_json_path("data.maintenance", true);

    Ok(())
}

#[laravel::test]
async fn unknown_color_modes_and_disabled_switches_stay_off(app: Application) -> laravel::Result<()> {
    set_setting("cms_color_mode", "unsupported").await?;
    set_setting("enable_client_buttons", "0").await?;
    set_setting("google_recaptcha_enabled", "0").await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.color_mode", "light")
        .assert_json_path("data.clients.flash_enabled", false)
        .assert_json_path("data.clients.air_enabled", false)
        .assert_json_path("data.clients.buttons_enabled", false)
        .assert_json_path("data.captcha.recaptcha_enabled", false)
        .assert_json_path("data.payments", json!({ "paypal_configured": false }));

    Ok(())
}

fn configured_hotel() -> Application {
    app::testing::configure()
        .with_envs([
            ("FLASH_CLIENT_ENABLED", "true"),
            ("AIR_CLIENT_ENABLED", "true"),
            ("GOOGLE_RECAPTCHA_SITE_KEY", "public-recaptcha-key"),
            ("TURNSTILE_SITE_KEY", "public-turnstile-key"),
            ("GOOGLE_RECAPTCHA_SECRET_KEY", "private-recaptcha-secret"),
            ("TURNSTILE_SECRET_KEY", "private-turnstile-secret"),
            ("PAYPAL_MODE", "sandbox"),
            ("PAYPAL_SANDBOX_CLIENT_ID", "private-paypal-client"),
            ("PAYPAL_SANDBOX_CLIENT_SECRET", "private-paypal-secret"),
            ("PAYPAL_CURRENCY", " eur "),
            ("ARTICLE_REACTIONS", "heart,fire"),
        ])
        .create()
}

#[laravel::test(app = configured_hotel)]
async fn integrations_are_shown_without_credentials(app: Application) -> laravel::Result<()> {
    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.clients.flash_enabled", true)
        .assert_json_path("data.clients.air_enabled", true)
        .assert_json_path("data.captcha.recaptcha_site_key", "public-recaptcha-key")
        .assert_json_path("data.captcha.turnstile_site_key", "public-turnstile-key")
        .assert_json_path("data.payments", json!({ "paypal_configured": true }))
        .assert_json_path("data.currency", "EUR")
        .assert_json_path("data.reactions", json!(["heart", "fire"]))
        .assert_dont_see("private-paypal-client")
        .assert_dont_see("private-paypal-secret")
        .assert_dont_see("private-recaptcha-secret")
        .assert_dont_see("private-turnstile-secret");

    Ok(())
}

fn paypal_without_secret() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYPAL_MODE", "sandbox"),
            ("PAYPAL_SANDBOX_CLIENT_ID", "client"),
            ("PAYPAL_SANDBOX_CLIENT_SECRET", " "),
        ])
        .create()
}

#[laravel::test(app = paypal_without_secret)]
async fn paypal_needs_both_credentials_for_its_mode(app: Application) -> laravel::Result<()> {
    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.payments.paypal_configured", false);

    Ok(())
}

#[laravel::test]
async fn the_locale_follows_the_accept_language_header(app: Application) -> laravel::Result<()> {
    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.locale", "en");

    app.get(route!(bootstrap::show)?)
        .header("accept-language", "da-DK,da;q=0.9,en;q=0.8")
        .await
        .assert_ok()
        .assert_json_path("data.locale", "da");

    app.get(route!(bootstrap::show)?)
        .header("accept-language", "ja;q=0.9,de;q=0.5")
        .await
        .assert_ok()
        .assert_json_path("data.locale", "de");

    app.get(route!(bootstrap::show)?)
        .header("accept-language", "ja")
        .await
        .assert_ok()
        .assert_json_path("data.locale", "en");

    Ok(())
}

#[laravel::test]
async fn the_status_shows_five_maintenance_tasks_per_page(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("maintenance_enabled", "1").await?;
    set_setting(
        "maintenance_message",
        "<p>Updating the hotel</p><script>alert(1)</script>",
    )
    .await?;
    let staff = User::factory().create().await?;
    create!(WebsiteMaintenanceTask::factory() { user: &staff, task: "Task 0", completed: true }).await?;
    for number in 1..6 {
        create!(WebsiteMaintenanceTask::factory() { user: &staff, task: format!("Task {number}") }).await?;
    }

    app.get(route!(status::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.installed", true)
        .assert_json_path("data.maintenance", true)
        .assert_json_path("data.mode", "headless")
        .assert_json_path("data.maintenance_message", "<p>Updating the hotel</p>")
        .assert_json_count_at("data.tasks.items", 5)
        .assert_json_path("data.tasks.current_page", 1)
        .assert_json_path("data.tasks.has_more", true)
        .assert_json_path("data.tasks.items.0.task", "Task 0")
        .assert_json_path("data.tasks.items.0.completed", true)
        .assert_json_path(
            "data.tasks.items.0.user",
            json!({ "username": staff.username, "look": staff.look }),
        );

    app.get(route!(status::show, page = 2)?)
        .await
        .assert_ok()
        .assert_json_count_at("data.tasks.items", 1)
        .assert_json_path("data.tasks.items.0.task", "Task 5")
        .assert_json_path("data.tasks.items.0.completed", false)
        .assert_json_path("data.tasks.current_page", 2)
        .assert_json_path("data.tasks.has_more", false);

    Ok(())
}

#[laravel::test]
async fn the_status_keeps_safe_formatting_in_the_message(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("maintenance_enabled", "1").await?;
    set_setting(
        "maintenance_message",
        r#"<h2 onclick="steal()">Back soon</h2><p style="color: red; position: fixed">We <a href="https://atom.test" target="_blank">update</a></p><iframe src="https://evil.test"></iframe>"#,
    )
    .await?;
    create!(WebsiteMaintenanceTask::factory() { task: "Without owner" }).await?;

    app.get(route!(status::show)?)
        .await
        .assert_ok()
        .assert_json_path_where("data.maintenance_message", |message: String| {
            message.contains("<h2>Back soon</h2>")
                && message.contains("color")
                && !message.contains("position")
                && message.contains(r#"href="https://atom.test""#)
                && !message.contains("iframe")
                && !message.contains("onclick")
        })
        .assert_json_path("data.tasks.items.0.user", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_status_hides_maintenance_content_when_the_hotel_is_open(app: Application) -> laravel::Result<()> {
    install_hotel().await?;
    set_setting("maintenance_enabled", "0").await?;
    set_setting("maintenance_message", "<p>Updating the hotel</p>").await?;
    WebsiteMaintenanceTask::factory().create().await?;

    app.get(route!(status::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.maintenance", false)
        .assert_json_path("data.maintenance_message", json!(null))
        .assert_json_path(
            "data.tasks",
            json!({ "items": [], "current_page": 1, "has_more": false }),
        );

    Ok(())
}

#[laravel::test]
async fn the_status_hides_tasks_before_installation(app: Application) -> laravel::Result<()> {
    set_setting("maintenance_enabled", "1").await?;
    WebsiteMaintenanceTask::factory().create().await?;

    app.get(route!(status::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.installed", false)
        .assert_json_path("data.maintenance", true)
        .assert_json_count_at("data.tasks.items", 0);

    Ok(())
}

async fn install_hotel() -> laravel::Result<()> {
    db::table("website_installation")
        .insert(values! { completed: true })
        .await?;

    Ok(())
}

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .filter(col("key").eq(key))
        .delete()
        .await?;
    create!(Setting::factory() { key: key, value: value }).await?;

    app::models::Settings::forget().await
}

async fn grant_permission(table: &str, permission: &str, min_rank: &str) -> laravel::Result<()> {
    db::table(table)
        .insert(values! { permission: permission, min_rank: min_rank })
        .await?;

    permissions::forget().await
}

#[laravel::test]
async fn a_captcha_switched_on_without_keys_is_shown_as_off(app: Application) -> laravel::Result<()> {
    set_setting("google_recaptcha_enabled", "1").await?;
    set_setting("cloudflare_turnstile_enabled", "1").await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.captcha.recaptcha_enabled", false)
        .assert_json_path("data.captcha.turnstile_enabled", false);

    Ok(())
}

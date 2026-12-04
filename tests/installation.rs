use app::actions::{installation, passwords};
use std::ffi::OsStr;

use app::models::User;
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::process;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::Value;

const BUILD_COMMAND: &str = "cd /srv/atom-nuxt && npm run build";

fn app_with_build_command() -> Application {
    app::testing::configure()
        .with_env("THEME_BUILD_COMMAND", BUILD_COMMAND)
        .create()
}

/// A hotel right after `migrate` and `db:seed`: Plus roles, the default content and the seeded `Admin` player.
async fn seeded_hotel(app: &Application) -> laravel::Result<String> {
    storage::fake("public")?;
    for (slug, security_level, weight) in [("default", 1, 0), ("manager", 6, 60), ("owner", 7, 90)] {
        db::table("roles")
            .insert(values! { slug: slug, name: slug, security_level: security_level, weight: weight })
            .await?;
    }
    app.seed(app::seeders::database).await;

    installation::setup_code().await
}

async fn setting(key: &str) -> laravel::Result<Option<String>> {
    db::table("website_settings")
        .filter(col("key").eq(key))
        .value("value")
        .await
}

fn unlocked(code: &str) -> Value {
    json!({ "installer": { "code": code } })
}

#[laravel::test]
async fn the_install_command_prepares_the_database_and_prints_the_setup_link(app: Application) -> laravel::Result<()> {
    let processes = process::fake();

    let output = app.command("install").await;

    output.assert_successful();
    processes
        .assert_ran_where(|process| process.arguments() == ["migrate", "--force"])
        .assert_ran_where(|process| process.arguments() == ["db:seed", "--force"]);
    let code = installation::setup_code().await?;
    output.assert_output_contains(&format!("/install/?code={code}"));

    Ok(())
}

#[laravel::test]
async fn the_install_command_stops_on_a_finished_hotel(app: Application) -> laravel::Result<()> {
    installation::complete().await?;
    let processes = process::fake();

    app.command("install")
        .await
        .assert_successful()
        .assert_output_contains("already installed");

    let binary = std::env::current_exe()?;
    processes.assert_not_ran(&format!("{} db:seed --force", binary.display()));

    Ok(())
}

#[laravel::test]
async fn the_installer_shows_nothing_until_the_setup_code_is_entered(app: Application) -> laravel::Result<()> {
    seeded_hotel(&app).await?;

    app.get("/api/install")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "installed": false, "unlocked": false, "in_progress": false } }));
    app.put("/api/install/settings")
        .json(json!({ "hotel_name": "Habbo" }))
        .await
        .assert_status(403);
    app.post("/api/install/unlock")
        .json(json!({ "code": "wrong" }))
        .await
        .assert_status(422)
        .assert_invalid(&["code"]);

    Ok(())
}

#[laravel::test]
async fn the_setup_code_unlocks_the_installer(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;

    let response = app.post("/api/install/unlock").json(json!({ "code": code })).await;

    response.assert_no_content();
    app.get("/api/install")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_json_path("data.unlocked", true)
        .assert_json_path("data.settings.hotel_name", "Atom")
        .assert_json_path("data.theme.current", "dusk")
        .assert_json_path("data.theme.options", json!(["atom", "dusk", "official"]))
        .assert_json_path("data.owner.claimable", true);

    Ok(())
}

#[laravel::test]
async fn the_owner_saves_the_hotel_settings(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;

    app.put("/api/install/settings")
        .with_session(unlocked(&code))
        .json(json!({
            "hotel_name": "Habbo",
            "cms_color_mode": "light",
            "start_credits": 2500,
            "disable_registration": "1",
            "theme": "official",
            "rcon_ip": "10.0.0.1",
        }))
        .await
        .assert_no_content();

    assert_eq!(setting("hotel_name").await?.as_deref(), Some("Habbo"));
    assert_eq!(setting("cms_color_mode").await?.as_deref(), Some("light"));
    assert_eq!(setting("start_credits").await?.as_deref(), Some("2500"));
    assert_eq!(setting("disable_registration").await?.as_deref(), Some("1"));
    assert_eq!(setting("theme").await?.as_deref(), Some("dusk"));
    assert_eq!(setting("rcon_ip").await?.as_deref(), Some("127.0.0.1"));

    Ok(())
}

#[laravel::test]
async fn hotel_settings_are_validated(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;

    app.put("/api/install/settings")
        .with_session(unlocked(&code))
        .json(json!({ "hotel_name": "", "cms_color_mode": "blue", "start_credits": -1, "disable_registration": "2" }))
        .await
        .assert_status(422)
        .assert_invalid(&["hotel_name", "cms_color_mode", "start_credits", "disable_registration"]);

    Ok(())
}

#[laravel::test(app = app_with_build_command)]
async fn choosing_a_theme_saves_it_and_starts_the_rebuild(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let _processes = process::fake();

    app.put("/api/install/theme")
        .with_session(unlocked(&code))
        .json(json!({ "theme": "official" }))
        .await
        .assert_ok()
        .assert_json_path("data.theme", "official")
        .assert_json_path("data.state", "building");

    assert_eq!(setting("theme").await?.as_deref(), Some("official"));

    Ok(())
}

#[laravel::test]
async fn without_a_build_command_the_owner_gets_the_manual_steps(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let processes = process::fake();

    app.put("/api/install/theme")
        .with_session(unlocked(&code))
        .json(json!({ "theme": "atom" }))
        .await
        .assert_ok()
        .assert_json_path("data.state", "manual");
    app.put("/api/install/theme")
        .with_session(unlocked(&code))
        .json(json!({ "theme": "habbo" }))
        .await
        .assert_status(422)
        .assert_invalid(&["theme"]);

    assert_eq!(setting("theme").await?.as_deref(), Some("atom"));
    processes.assert_nothing_ran();

    Ok(())
}

#[laravel::test(app = app_with_build_command)]
async fn the_rebuild_runs_the_build_command_for_the_chosen_theme(_app: Application) -> laravel::Result<()> {
    let processes = process::fake().with("*npm run build*", "Building official\nDone\n");

    installation::rebuild_theme("official").await?;

    processes.assert_ran_where(|process| {
        process.command().contains(BUILD_COMMAND) && process.env("ATOM_THEME") == Some(OsStr::new("official"))
    });
    let build = installation::theme_build().await?;
    assert_eq!(build.state, installation::BuildState::Succeeded);
    assert!(build.output.contains("Done"));

    Ok(())
}

#[laravel::test(app = app_with_build_command)]
async fn a_failed_rebuild_keeps_its_output(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let _processes = process::fake().with(
        "*npm run build*",
        process::result().error_output("npm ERR! missing\n").exit_code(1),
    );

    installation::rebuild_theme("atom").await?;

    app.get("/api/install/theme")
        .with_session(unlocked(&code))
        .await
        .assert_ok()
        .assert_json_path("data.state", "failed")
        .assert_json_path("data.output", "npm ERR! missing\n");

    Ok(())
}

#[laravel::test]
async fn the_owner_claims_the_seeded_admin_account(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let admin = User::first_where(User::username.eq("Admin")).await?.unwrap();

    app.put("/api/install/owner")
        .with_session(unlocked(&code))
        .json(json!({
            "username": "Dennis",
            "mail": "owner@example.com",
            "password": "Sup3rSecret!",
            "password_confirmation": "Sup3rSecret!",
        }))
        .await
        .assert_no_content();

    let owner = User::find(admin.id).await?.unwrap();
    assert_eq!(owner.username, "Dennis");
    assert_eq!(owner.mail.as_deref(), Some("owner@example.com"));
    assert!(passwords::matches(owner.password.as_ref(), "Sup3rSecret!").await);
    app.assert_database_missing("users", json!({ "username": "Admin" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_owner_account_is_validated(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    create!(User::factory() { username: "Taken" }).await?;

    app.put("/api/install/owner")
        .with_session(unlocked(&code))
        .json(json!({ "username": "Taken", "mail": "nope", "password": "short", "password_confirmation": "short" }))
        .await
        .assert_status(422)
        .assert_invalid(&["username", "mail", "password"]);
    app.put("/api/install/owner")
        .with_session(unlocked(&code))
        .json(json!({
            "username": "Admin",
            "mail": "owner@example.com",
            "password": "Sup3rSecret!",
            "password_confirmation": "Sup3rSecret!",
        }))
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn a_hotel_with_its_own_top_staff_member_has_no_account_to_claim(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    db::table("roles")
        .insert(values! { slug: "owner", name: "owner", security_level: 7, weight: 90 })
        .await?;
    let owner = User::factory().ranked(7).create().await?;
    app.seed(app::seeders::database).await;
    let code = installation::setup_code().await?;

    app.get("/api/install")
        .with_session(unlocked(&code))
        .await
        .assert_json_path("data.owner.claimable", false)
        .assert_json_path("data.owner.username", owner.username.as_str());
    app.put("/api/install/owner")
        .with_session(unlocked(&code))
        .json(json!({
            "username": "Dennis",
            "mail": "owner@example.com",
            "password": "Sup3rSecret!",
            "password_confirmation": "Sup3rSecret!",
        }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn finishing_the_installation_opens_the_hotel_and_closes_the_installer(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;

    app.post("/api/install/complete")
        .with_session(unlocked(&code))
        .await
        .assert_no_content();

    app.get("/api/v1/bootstrap")
        .await
        .assert_json_path("data.installed", true);
    app.get("/api/install")
        .with_session(unlocked(&code))
        .await
        .assert_exact_json(json!({ "data": { "installed": true, "unlocked": false, "in_progress": false } }));
    app.put("/api/install/settings")
        .with_session(unlocked(&code))
        .json(json!({ "hotel_name": "Habbo" }))
        .await
        .assert_status(403);
    app.post("/api/install/unlock")
        .json(json!({ "code": code }))
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn a_new_setup_code_locks_out_old_sessions(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let _processes = process::fake();
    app.command("install").await.assert_successful();

    assert_ne!(installation::setup_code().await?, code);
    app.put("/api/install/settings")
        .with_session(unlocked(&code))
        .json(json!({ "hotel_name": "Habbo" }))
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test(app = app_with_build_command)]
async fn only_one_theme_build_runs_at_a_time(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let _processes = process::fake();
    laravel::cache::put(
        "installer:theme-build",
        json!({ "theme": "atom", "state": "building", "output": "" }),
        10.minutes(),
    )
    .await?;

    app.put("/api/install/theme")
        .with_session(unlocked(&code))
        .json(json!({ "theme": "official" }))
        .await
        .assert_status(409);

    assert_eq!(setting("theme").await?.as_deref(), Some("dusk"));

    Ok(())
}

#[laravel::test]
async fn other_addresses_only_see_that_the_hotel_is_being_installed(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    app.post("/api/install/unlock")
        .with_ip([10, 0, 0, 1])
        .json(json!({ "code": code }))
        .await
        .assert_no_content();

    app.get("/api/install")
        .with_ip([10, 0, 0, 2])
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "installed": false, "unlocked": false, "in_progress": true } }));
    app.post("/api/install/unlock")
        .with_ip([10, 0, 0, 2])
        .json(json!({ "code": code }))
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test]
async fn an_unlocked_session_does_not_work_from_another_address(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    let response = app
        .post("/api/install/unlock")
        .with_ip([10, 0, 0, 1])
        .json(json!({ "code": code }))
        .await;

    app.put("/api/install/settings")
        .with_ip([10, 0, 0, 2])
        .with_cookies_from(&response)
        .json(json!({ "hotel_name": "Habbo" }))
        .await
        .assert_status(403);
    app.get("/api/install")
        .with_ip([10, 0, 0, 2])
        .with_cookies_from(&response)
        .await
        .assert_json_path("data.unlocked", false)
        .assert_json_path("data.in_progress", true);
    app.get("/api/install")
        .with_ip([10, 0, 0, 1])
        .with_cookies_from(&response)
        .await
        .assert_json_path("data.unlocked", true)
        .assert_json_path("data.in_progress", false);

    Ok(())
}

#[laravel::test]
async fn a_new_setup_code_lets_another_address_take_over(app: Application) -> laravel::Result<()> {
    let code = seeded_hotel(&app).await?;
    app.post("/api/install/unlock")
        .with_ip([10, 0, 0, 1])
        .json(json!({ "code": code }))
        .await
        .assert_no_content();
    let _processes = process::fake();
    app.command("install").await.assert_successful();

    let code = installation::setup_code().await?;
    app.post("/api/install/unlock")
        .with_ip([10, 0, 0, 2])
        .json(json!({ "code": code }))
        .await
        .assert_no_content();

    Ok(())
}

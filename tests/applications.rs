use app::http::handlers::applications;
use app::models::{Role, User, WebsiteOpenPosition, WebsiteStaffApplication, WebsiteTeam};
use laravel::db;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const CONTENT: &str = "I would love to help moderate the hotel.";

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(db::values! { key: key, value: value, comment: "" })
        .await?;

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

#[laravel::test]
async fn guests_cannot_read_or_apply_for_positions(app: Application) -> laravel::Result<()> {
    let position = WebsiteOpenPosition::factory().create().await?;

    app.get(route!(applications::index)?)
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.get(route!(applications::show, &position)?)
        .json(json!({}))
        .await
        .assert_unauthorized();
    app.post(route!(applications::store, &position)?)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_unauthorized();

    app.assert_database_empty("website_staff_applications").await;

    Ok(())
}

#[laravel::test]
async fn players_see_open_rank_and_team_positions(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let role = create!(Role::factory().staff() {
        name: "Moderator",
        badge_code: "MOD",
        description: "Keeps the hotel safe",
    })
    .await?;
    let rank = create!(WebsiteOpenPosition::factory() { permission: &role, description: "Help us moderate." }).await?;
    let team = create!(WebsiteTeam::factory() {
        rank_name: "Events Crew",
        badge: "EVT",
        staff_color: "#123456",
        job_description: "Hosts events",
    })
    .await?;
    let team_position = create!(WebsiteOpenPosition::factory().for_team() { team: &team }).await?;
    WebsiteOpenPosition::factory().closed().create().await?;

    app.get(route!(applications::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json(json!({ "data": [
            {
                "id": rank.id,
                "application_status": null,
                "kind": "rank",
                "name": "Moderator",
                "badge": "MOD",
                "color": "",
                "description": "Help us moderate.",
                "group_description": "Keeps the hotel safe",
            },
            {
                "id": team_position.id,
                "kind": "team",
                "name": "Events Crew",
                "badge": "EVT",
                "color": "#123456",
                "group_description": "Hosts events",
            },
        ] }));

    app.get(route!(applications::index, kind = "team")?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", team_position.id);

    Ok(())
}

#[laravel::test]
async fn an_unknown_position_kind_is_rejected(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get(route!(applications::index, kind = "admin")?)
        .acting_as(&player)
        .header("accept", "application/json")
        .await
        .assert_unprocessable()
        .assert_invalid(&["kind"]);

    Ok(())
}

#[laravel::test]
async fn players_see_only_their_own_team_application_status(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let other = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().for_team().create().await?;
    create!(WebsiteStaffApplication::factory() {
        user: &player,
        team_id: position.team_id,
        status: "approved",
    })
    .await?;

    app.get(route!(applications::show, &position)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.application_status", "approved");

    app.get(route!(applications::index, kind = "team")?)
        .acting_as(&player)
        .await
        .assert_json_path("data.0.application_status", "approved");

    app.get(route!(applications::show, &position)?)
        .acting_as(&other)
        .await
        .assert_ok()
        .assert_json_path("data.application_status", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_position_shows_its_application_window(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = create!(WebsiteOpenPosition::factory() {
        apply_from: "2020-01-01T10:00:00Z".parse::<laravel::time::Timestamp>()?,
        apply_to: "2099-01-01T10:00:00Z".parse::<laravel::time::Timestamp>()?,
    })
    .await?;

    app.get(route!(applications::show, &position)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.apply_from", "2020-01-01T10:00:00+00:00")
        .assert_json_path("data.apply_to", "2099-01-01T10:00:00+00:00");

    Ok(())
}

#[laravel::test]
async fn a_closed_position_cannot_be_read_or_applied_for(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().closed().create().await?;

    app.get(route!(applications::show, &position)?)
        .acting_as(&player)
        .await
        .assert_not_found();

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_not_found();

    app.assert_database_empty("website_staff_applications").await;

    Ok(())
}

#[laravel::test]
async fn a_position_without_date_bounds_stays_open(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().always_open().create().await?;

    app.get(route!(applications::show, &position)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.apply_from", json!(null));

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn players_apply_for_a_rank_position_once(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().create().await?;
    let rank_id = position.permission_id.expect("rank positions have a role");

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_created();

    app.assert_database_has(
        "website_staff_applications",
        json!({
            "user_id": player.id,
            "rank_id": rank_id,
            "team_id": null,
            "content": CONTENT,
            "status": "pending",
            "application_key": format!("rank:{}:{rank_id}", player.id),
        }),
    )
    .await;

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": "Trying to apply a second time." }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("content", "You have already applied for this position.")]);

    app.assert_database_count("website_staff_applications", 1).await;

    Ok(())
}

#[laravel::test]
async fn players_apply_for_a_team_once(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().for_team().create().await?;
    let team_id = position.team_id.expect("team positions have a team");

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_created();

    app.assert_database_has(
        "website_staff_applications",
        json!({
            "user_id": player.id,
            "rank_id": null,
            "team_id": team_id,
            "application_key": format!("team:{}:{team_id}", player.id),
        }),
    )
    .await;

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": "Trying to apply a second time." }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("content", "You have already applied for this team.")]);

    app.assert_database_count("website_staff_applications", 1).await;

    Ok(())
}

#[laravel::test]
async fn application_content_is_required_and_bounded(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().create().await?;

    for content in [json!(null), json!("Too short"), json!("a".repeat(5001))] {
        app.post(route!(applications::store, &position)?)
            .acting_as(&player)
            .json(json!({ "content": content }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["content"]);
    }

    app.assert_database_empty("website_staff_applications").await;

    Ok(())
}

#[laravel::test]
async fn an_unknown_position_is_not_found(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post("/api/v1/applications/999999999")
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn applications_need_a_solved_recaptcha_when_it_is_enabled(app: Application) -> laravel::Result<()> {
    set_setting("google_recaptcha_enabled", "1").await?;
    let http = client::fake()
        .with("www.google.com/recaptcha/*", |request: &client::Request| {
            if request.data()["response"] == "good-token" {
                json!({ "success": true })
            } else {
                json!({ "success": false })
            }
        })
        .prevent_stray_requests();
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().create().await?;

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("g-recaptcha-response", "The Google recaptcha must be completed")]);

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT, "g-recaptcha-response": "bad-token" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("g-recaptcha-response", "The Google recaptcha was not successful.")]);

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT, "g-recaptcha-response": "good-token" }))
        .await
        .assert_created();

    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = app_with_captcha_keys)]
async fn applications_need_a_solved_turnstile_when_it_is_enabled(app: Application) -> laravel::Result<()> {
    set_setting("cloudflare_turnstile_enabled", "1").await?;
    let http = client::fake()
        .with("challenges.cloudflare.com/*", |request: &client::Request| {
            if request.data()["response"] == "good-token" && request.data()["secret"] == "turnstile-secret" {
                json!({ "success": true })
            } else {
                json!({ "success": false, "error-codes": ["invalid-input-response"] })
            }
        })
        .prevent_stray_requests();
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().create().await?;

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("cf-turnstile-response", "Please verify that you are not a robot.")]);

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT, "cf-turnstile-response": "bad-token" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[(
            "cf-turnstile-response",
            "The response parameter is invalid or has expired.",
        )]);

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT, "cf-turnstile-response": "good-token" }))
        .await
        .assert_created();

    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn applications_are_throttled_to_ten_a_minute(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let position = WebsiteOpenPosition::factory().closed().create().await?;

    for _ in 0..10 {
        app.post(route!(applications::store, &position)?)
            .acting_as(&player)
            .json(json!({ "content": CONTENT }))
            .await
            .assert_not_found();
    }

    app.post(route!(applications::store, &position)?)
        .acting_as(&player)
        .json(json!({ "content": CONTENT }))
        .await
        .assert_too_many_requests();

    Ok(())
}

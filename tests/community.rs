use app::http::handlers::{leaderboards, online_users, photos, rules, staff, teams, users};
use app::models::{Role, User, UserRole, WebsiteRule, WebsiteRuleCategory, WebsiteTeam};
use laravel::db;
use laravel::model::{create, joined};
use laravel::testing::prelude::*;
use laravel::time::civil::DateTime;

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(db::values! { key: key, value: value, comment: "" })
        .await?;

    Ok(())
}

#[laravel::test]
async fn guests_see_only_the_players_in_the_hotel(app: Application) -> laravel::Result<()> {
    let online = User::factory().online().create().await?;
    User::factory().create().await?;

    app.get(route!(online_users::index)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json(json!({ "data": [{
            "id": online.id,
            "username": online.username,
            "motto": "I love Atom hotel",
            "look": online.look,
            "online": true,
        }] }))
        .assert_json_missing_path("data.0.mail");

    Ok(())
}

#[laravel::test]
async fn usernames_are_searched_by_prefix(app: Application) -> laravel::Result<()> {
    let alpha = create!(User::factory() { username: "AlphaOne" }).await?;
    create!(User::factory() { username: "AlphaTwo" }).await?;
    create!(User::factory() { username: "Beta" }).await?;

    app.get(route!(users::index, q = "Alp")?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_exact_json(json!({ "data": [
            { "username": "AlphaOne", "look": alpha.look },
            { "username": "AlphaTwo", "look": alpha.look },
        ] }));

    Ok(())
}

#[laravel::test]
async fn a_search_returns_at_most_eight_players(app: Application) -> laravel::Result<()> {
    for index in 0..10 {
        create!(User::factory() { username: format!("Gamma{index}") }).await?;
    }

    app.get(route!(users::index, q = "Gamma")?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data", 8);

    Ok(())
}

#[laravel::test]
async fn search_wildcards_match_only_themselves(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "Delta" }).await?;

    app.get(route!(users::index, q = "D%")?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);

    Ok(())
}

#[laravel::test]
async fn short_or_missing_searches_return_nothing(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "Epsilon" }).await?;

    app.get(route!(users::index, q = "E")?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": [] }));

    app.get(route!(users::index)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": [] }));

    Ok(())
}

#[laravel::test]
async fn a_search_longer_than_25_characters_is_rejected(app: Application) -> laravel::Result<()> {
    app.get(route!(users::index, q = "a".repeat(26))?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["q"]);

    Ok(())
}

#[laravel::test]
async fn guests_read_a_public_profile_by_username(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get(format!("/api/v1/users/{}", player.username))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": {
            "id": player.id,
            "username": player.username,
            "motto": "I love Atom hotel",
            "look": player.look,
            "online": false,
        } }));

    Ok(())
}

#[laravel::test]
async fn an_unknown_profile_is_not_found(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/users/NobodyHere")
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_read_member_only_community_pages(app: Application) -> laravel::Result<()> {
    for url in [
        route!(staff::index)?,
        route!(teams::index)?,
        route!(leaderboards::index)?,
        route!(photos::index)?,
    ] {
        app.get(url).json(json!({})).await.assert_unauthorized();
    }

    Ok(())
}

#[laravel::test]
async fn players_see_staff_roles_with_their_active_members(app: Application) -> laravel::Result<()> {
    let viewer = User::factory().create().await?;
    let owner = create!(Role::factory().staff() { name: "Owner", weight: 10, description: "Runs the hotel" }).await?;
    let moderator = create!(Role::factory().staff() { name: "Moderator", weight: 5 }).await?;
    create!(Role::factory() { name: "Member" }).await?;
    let boss = User::factory().create().await?;
    let former = User::factory().create().await?;
    owner.users().attach(&boss).await?;
    let expired = "2020-01-01T00:00:00".parse::<DateTime>()?;
    moderator
        .users()
        .attach((&former, joined!(UserRole { expires_at: expired })))
        .await?;

    app.get(route!(staff::index)?)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json(json!({ "data": [
            {
                "id": owner.id,
                "name": "Owner",
                "badge": "ADM",
                "color": "",
                "background": "staff-bg.png",
                "description": "Runs the hotel",
                "users": [{ "id": boss.id, "username": boss.username, "online": false }],
            },
            { "id": moderator.id, "name": "Moderator", "users": [] },
        ] }));

    Ok(())
}

#[laravel::test]
async fn hidden_staff_are_only_shown_to_privileged_viewers(app: Application) -> laravel::Result<()> {
    set_setting("min_rank_to_see_hidden_staff", "7").await?;
    let player = User::factory().create().await?;
    let privileged = User::factory().ranked(7u32).create().await?;
    let visible_role = create!(Role::factory().staff() { name: "Visible", weight: 2 }).await?;
    let hidden_role = create!(Role::factory().staff().hidden() { name: "Secret", weight: 1 }).await?;
    let visible = User::factory().create().await?;
    let hidden = User::factory().create().hidden_staff(true).await?;
    visible_role.users().attach([&visible, &hidden]).await?;
    hidden_role.users().attach(&visible).await?;

    app.get(route!(staff::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_count_at("data.0.users", 1)
        .assert_json_path("data.0.users.0.id", visible.id);

    app.get(route!(staff::index)?)
        .acting_as(&privileged)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_count_at("data.0.users", 2)
        .assert_json_path("data.1.name", "Secret");

    Ok(())
}

#[laravel::test]
async fn players_see_visible_teams_with_their_members(app: Application) -> laravel::Result<()> {
    let viewer = User::factory().create().await?;
    let older = create!(WebsiteTeam::factory() { rank_name: "Builders" }).await?;
    let newer = create!(WebsiteTeam::factory() {
        rank_name: "Events Crew",
        badge: "EVT",
        staff_color: "#123456",
        staff_background: "events.png",
        job_description: "Hosts events",
    })
    .await?;
    create!(WebsiteTeam::factory().hidden() { rank_name: "Secret Team" }).await?;
    let member = User::factory().create().team_id(newer.id).await?;

    app.get(route!(teams::index)?)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json(json!({ "data": [
            {
                "id": newer.id,
                "name": "Events Crew",
                "badge": "EVT",
                "color": "#123456",
                "background": "events.png",
                "description": "Hosts events",
                "users": [{ "id": member.id, "username": member.username }],
            },
            { "id": older.id, "name": "Builders", "users": [] },
        ] }));

    Ok(())
}

#[laravel::test]
async fn leaderboards_rank_players_and_leave_out_staff(app: Application) -> laravel::Result<()> {
    set_setting("min_staff_rank", "5").await?;
    let viewer = User::factory().create().credits(0).await?;
    let rich = User::factory().create().credits(9000).await?;
    let poor = User::factory().create().credits(100).await?;
    let staff = User::factory().ranked(5u32).create().credits(99999).await?;
    db::table("user_currencies")
        .insert([
            db::values! { user_id: poor.id, type: 0, amount: 700 },
            db::values! { user_id: rich.id, type: 5, amount: 40 },
            db::values! { user_id: staff.id, type: 0, amount: 99999 },
        ])
        .await?;
    db::table("user_statistics")
        .insert([
            db::values! { id: rich.id, OnlineTime: 50, Respect: 3, AchievementScore: 10 },
            db::values! { id: poor.id, OnlineTime: 500, Respect: 1, AchievementScore: 99 },
        ])
        .await?;

    app.get(route!(leaderboards::index)?)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_json(json!({ "data": {
            "credits": [
                { "user": { "id": rich.id, "username": rich.username, "online": false }, "value": 9000 },
                { "user": { "id": poor.id }, "value": 100 },
            ],
            "duckets": [{ "user": { "id": poor.id }, "value": 700 }],
            "diamonds": [{ "user": { "id": rich.id }, "value": 40 }],
            "mostOnline": [{ "user": { "id": poor.id }, "value": 500 }, { "user": { "id": rich.id }, "value": 50 }],
            "respectsReceived": [{ "user": { "id": rich.id }, "value": 3 }],
            "achievementScores": [{ "user": { "id": poor.id }, "value": 99 }],
        } }))
        .assert_json_missing(json!({ "id": staff.id }));

    Ok(())
}

#[laravel::test]
async fn a_full_leaderboard_breaks_ties_by_the_oldest_player(app: Application) -> laravel::Result<()> {
    set_setting("min_staff_rank", "5").await?;
    let values = [50, 40, 40, 30, 30, 30, 20, 10, 10, 10, 10];
    let mut players = Vec::new();
    for value in values {
        let player = User::factory().create().credits(value).await?;
        db::table("user_currencies")
            .insert([
                db::values! { user_id: player.id, type: 0, amount: value },
                db::values! { user_id: player.id, type: 5, amount: value },
            ])
            .await?;
        db::table("user_statistics")
            .insert(db::values! { id: player.id, OnlineTime: value, Respect: value, AchievementScore: value })
            .await?;
        players.push(player);
    }
    let staff = User::factory().ranked(5u32).create().credits(99999).await?;
    db::table("user_currencies")
        .insert([
            db::values! { user_id: staff.id, type: 0, amount: 99999 },
            db::values! { user_id: staff.id, type: 5, amount: 99999 },
        ])
        .await?;
    db::table("user_statistics")
        .insert(db::values! { id: staff.id, OnlineTime: 99999, Respect: 99999, AchievementScore: 99999 })
        .await?;
    let viewer = User::factory().create().credits(0).await?;

    let expected: Vec<_> = players[..9]
        .iter()
        .zip(values)
        .map(|(player, value)| json!({ "user": { "id": player.id }, "value": value }))
        .collect();
    let response = app.get(route!(leaderboards::index)?).acting_as(&viewer).await;
    response.assert_ok();
    for board in [
        "credits",
        "duckets",
        "diamonds",
        "mostOnline",
        "respectsReceived",
        "achievementScores",
    ] {
        response
            .assert_json_count_at(&format!("data.{board}"), 9)
            .assert_json(json!({ "data": { board: expected } }));
    }

    Ok(())
}

#[laravel::test]
async fn leaderboards_keep_the_staff_list_for_the_cache_timer(app: Application) -> laravel::Result<()> {
    set_setting("min_staff_rank", "5").await?;
    set_setting("enable_caching", "1").await?;
    set_setting("cache_timer", "60").await?;
    let viewer = User::factory().create().credits(0).await?;
    User::factory().ranked(5u32).create().credits(99999).await?;

    app.get(route!(leaderboards::index)?)
        .acting_as(&viewer)
        .await
        .assert_ok();

    let promoted = User::factory().ranked(5u32).create().credits(50000).await?;

    app.get(route!(leaderboards::index)?)
        .acting_as(&viewer)
        .await
        .assert_json_path("data.credits.0.user.id", promoted.id);

    app.travel(61.minutes());

    app.get(route!(leaderboards::index)?)
        .acting_as(&viewer)
        .await
        .assert_json_path("data.credits.0.user.id", viewer.id);

    Ok(())
}

#[laravel::test]
async fn photos_are_not_available_on_plus(app: Application) -> laravel::Result<()> {
    let viewer = User::factory().create().await?;

    app.get(route!(photos::index)?)
        .acting_as(&viewer)
        .await
        .assert_not_found()
        .assert_json_path("code", "feature_unavailable");

    Ok(())
}

#[laravel::test]
async fn guests_read_the_hotel_rules_by_category(app: Application) -> laravel::Result<()> {
    let category = create!(WebsiteRuleCategory::factory() {
        name: "Safety",
        description: "Stay safe",
        badge: "SAFE",
    })
    .await?;
    let rule = create!(WebsiteRule::factory() {
        category: &category,
        paragraph: "1.1",
        rule: "Never share your password.",
    })
    .await?;

    app.get(route!(rules::index)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": [{
            "id": category.id,
            "name": "Safety",
            "description": "Stay safe",
            "badge": "SAFE",
            "rules": [{ "id": rule.id, "paragraph": "1.1", "rule": "Never share your password." }],
        }] }));

    Ok(())
}

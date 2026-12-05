use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_read_the_number_of_players_in_the_hotel(app: Application) -> laravel::Result<()> {
    User::factory().online().count(2).create().await?;
    User::factory().create().await?;

    app.get("/api/online-count")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "onlineCount": 2 } }));

    Ok(())
}

#[laravel::test]
async fn the_online_count_allows_fifty_requests_a_minute(app: Application) -> laravel::Result<()> {
    for _ in 0..50 {
        app.get("/api/online-count").await.assert_ok();
    }

    app.get("/api/online-count").await.assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn guests_list_the_players_in_the_hotel(app: Application) -> laravel::Result<()> {
    let online = User::factory().online().create().await?;
    User::factory().create().await?;

    app.get("/api/online-users")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": [{
            "username": online.username,
            "motto": "I love Atom hotel",
            "look": online.look,
        }] }));

    Ok(())
}

#[laravel::test]
async fn guests_read_a_player_by_username(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get(format!("/api/user/{}", player.username))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": {
            "username": player.username,
            "motto": "I love Atom hotel",
            "look": player.look,
        } }));

    Ok(())
}

#[laravel::test]
async fn an_unknown_player_is_not_found(app: Application) -> laravel::Result<()> {
    app.get("/api/user/NobodyHere")
        .await
        .assert_not_found()
        .assert_exact_json(json!({ "message": "User not found." }));

    Ok(())
}

#[laravel::test]
async fn the_legacy_search_returns_a_plain_list(app: Application) -> laravel::Result<()> {
    let alpha = create!(User::factory() { username: "AlphaOne" }).await?;
    create!(User::factory() { username: "Beta" }).await?;

    app.get("/api/users/search?q=Alp")
        .await
        .assert_ok()
        .assert_exact_json(json!([{ "username": "AlphaOne", "look": alpha.look }]));

    Ok(())
}

#[laravel::test]
async fn the_legacy_search_matches_wildcards_literally(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "Delta" }).await?;

    app.get("/api/users/search?q=D%25")
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn short_or_missing_legacy_searches_return_an_empty_list(app: Application) -> laravel::Result<()> {
    create!(User::factory() { username: "Epsilon" }).await?;

    app.get("/api/users/search?q=E")
        .await
        .assert_ok()
        .assert_exact_json(json!([]));
    app.get("/api/users/search")
        .await
        .assert_ok()
        .assert_exact_json(json!([]));

    Ok(())
}

#[laravel::test]
async fn a_legacy_search_longer_than_25_characters_is_rejected(app: Application) -> laravel::Result<()> {
    app.get(format!("/api/users/search?q={}", "a".repeat(26)))
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["q"]);

    Ok(())
}

fn app_with_an_avatar_imager() -> Application {
    app::testing::configure()
        .with_envs([
            ("AVATAR_IMAGER_SECRET", "s".repeat(64)),
            ("AVATAR_IMAGER_VERSION", "3".to_owned()),
            ("AVATAR_IMAGER_URL", "/avatars/".to_owned()),
        ])
        .create()
}

fn app_with_a_short_avatar_secret() -> Application {
    app::testing::configure()
        .with_env("AVATAR_IMAGER_SECRET", "s".repeat(31))
        .create()
}

fn app_with_the_shortest_avatar_secret() -> Application {
    app::testing::configure()
        .with_env("AVATAR_IMAGER_SECRET", "s".repeat(32))
        .create()
}

fn avatar_url(path: &str) -> String {
    format!(
        "{}/avatars/v3/{path}",
        laravel::config().app.url.as_str().trim_end_matches('/')
    )
}

#[laravel::test]
async fn avatar_images_are_not_found_without_a_renderer(app: Application) -> laravel::Result<()> {
    app.get("/api/avatar-image?figure=hr-100").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_a_short_avatar_secret)]
async fn avatar_images_need_a_long_secret(app: Application) -> laravel::Result<()> {
    app.get("/api/avatar-image?figure=hr-100").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = app_with_the_shortest_avatar_secret)]
async fn a_secret_of_32_characters_is_long_enough(app: Application) -> laravel::Result<()> {
    app.get("/api/avatar-image?figure=hr-100").await.assert_status(302);

    Ok(())
}

#[laravel::test(app = app_with_an_avatar_imager)]
async fn a_worn_look_redirects_to_its_signed_image(app: Application) -> laravel::Result<()> {
    create!(User::factory() { look: "hr-100.hd-180-1", gender: "F" }).await?;

    app.get("/api/avatar-image?figure=hr-100.hd-180-1&direction=3&head_direction=3&gesture=sml&action=wav&frame=0")
        .await
        .assert_redirect_to(avatar_url(
            "hr-100.hd-180-1/daf3edebd3c0062d.f-m-full-3-3-std-wave-sml-0-0-0-still.png",
        ))
        .assert_header("cache-control", "public, max-age=86400");

    Ok(())
}

#[laravel::test(app = app_with_an_avatar_imager)]
async fn a_look_saved_with_a_trailing_dot_draws_a_head(app: Application) -> laravel::Result<()> {
    create!(User::factory() { look: "hr-100.hd-180-1.", gender: "M" }).await?;

    app.get("/api/avatar-image?figure=hr-100.hd-180-1.&headonly=1&size=s")
        .await
        .assert_redirect_to(avatar_url(
            "hr-100.hd-180-1/333c67cb4b666866.m-s-head-2-2-std-none-nrm-0-0-0-still.png",
        ));

    Ok(())
}

#[laravel::test(app = app_with_an_avatar_imager)]
async fn avatar_actions_set_the_posture_and_hand_item(app: Application) -> laravel::Result<()> {
    create!(User::factory() { look: "hr-115-42.hd-190-1", gender: "M" }).await?;

    app.get("/api/avatar-image?figure=hr-115-42.hd-190-1&direction=5&head_direction=1&action=sit,crr=12")
        .await
        .assert_redirect_to(avatar_url(
            "hr-115-42.hd-190-1/de3e0595e63d8ce4.m-m-full-5-5-sit-none-nrm-0-0-12-still.png",
        ));

    Ok(())
}

#[laravel::test(app = app_with_an_avatar_imager)]
async fn a_waving_avatar_without_a_frame_is_animated(app: Application) -> laravel::Result<()> {
    create!(User::factory() { look: "hr-100.hd-180-1", gender: "M" }).await?;

    app.get("/api/avatar-image?figure=hr-100.hd-180-1&action=wav")
        .await
        .assert_redirect_to(avatar_url(
            "hr-100.hd-180-1/a1abbf28d9c76bfe.m-m-full-2-2-std-wave-nrm-0-0-0-anim.png",
        ));

    Ok(())
}

#[laravel::test(app = app_with_an_avatar_imager)]
async fn a_look_nobody_wears_draws_the_default_figure(app: Application) -> laravel::Result<()> {
    app.get("/api/avatar-image?figure=hr-999")
        .await
        .assert_redirect_to(avatar_url(
            "hr-100-61.hd-180-1.ch-210-66.lg-270-110.sh-305-62/889ea653357ab2ba.m-m-full-2-2-std-none-nrm-0-0-0-still.png",
        ))
        .assert_header("cache-control", "no-store");

    Ok(())
}

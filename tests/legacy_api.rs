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

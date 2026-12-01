use app::http::handlers::bootstrap;
use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_hotel_without_a_viewer(app: Application) -> laravel::Result<()> {
    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.emulator", "plus")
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
        .assert_json_path("data.viewer.username", player.username.as_str());

    Ok(())
}

#[laravel::test]
async fn the_online_count_only_counts_players_in_the_hotel(app: Application) -> laravel::Result<()> {
    User::factory().online().count(2).create().await?;
    User::factory().create().await?;

    app.get(route!(bootstrap::show)?)
        .await
        .assert_ok()
        .assert_json_path("data.online_count", 2);

    Ok(())
}

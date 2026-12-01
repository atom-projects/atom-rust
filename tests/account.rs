use app::http::handlers::account;
use app::models::User;
use laravel::testing::prelude::*;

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
    let player = User::factory().create().credits(500).await?;

    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.id", player.id)
        .assert_json_path("data.username", player.username.as_str())
        .assert_json_path("data.mail", player.mail.as_deref())
        .assert_json_path("data.balances.credits", 500)
        .assert_json_missing_path("data.password");

    Ok(())
}

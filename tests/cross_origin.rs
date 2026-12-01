use app::http::handlers::csrf_cookies;
use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_receive_the_csrf_cookie(app: Application) -> laravel::Result<()> {
    app.get(route!(csrf_cookies::show)?)
        .await
        .assert_no_content()
        .assert_cookie_present("XSRF-TOKEN");

    Ok(())
}

#[laravel::test]
async fn players_receive_the_csrf_cookie_on_a_json_request(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get("/sanctum/csrf-cookie")
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_no_content()
        .assert_cookie_present("XSRF-TOKEN");

    Ok(())
}

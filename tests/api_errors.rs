use app::http::handlers::{account, article_comments, sessions};
use app::models::{Article, Ban, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_guest_gets_the_unauthenticated_code(app: Application) -> laravel::Result<()> {
    app.get(route!(account::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized()
        .assert_json_path("code", "unauthenticated")
        .assert_json_path("message", "Unauthenticated.");

    Ok(())
}

#[laravel::test]
async fn an_unknown_api_path_gets_the_not_found_code(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/no-such-route")
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "not_found");

    Ok(())
}

#[laravel::test]
async fn invalid_input_keeps_its_field_errors_and_gets_a_code(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.post(route!(article_comments::store, &article)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("code", "validation_failed")
        .assert_invalid(&["comment"]);

    Ok(())
}

#[laravel::test]
async fn a_response_that_already_has_a_code_keeps_it(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    Ban::factory().user(&player).create().await?;

    app.get(route!(account::show)?)
        .acting_as(&player)
        .await
        .assert_forbidden()
        .assert_json_path("code", "account_banned");

    Ok(())
}

#[laravel::test]
async fn errors_outside_the_api_get_no_code(app: Application) -> laravel::Result<()> {
    app.post(route!(sessions::store)?)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_missing_path("code");

    Ok(())
}

#[laravel::test]
async fn the_api_allows_sixty_requests_a_minute_for_each_client(app: Application) -> laravel::Result<()> {
    for _ in 0..60 {
        app.get(route!(app::http::handlers::status::show)?).await.assert_ok();
    }

    app.get(route!(app::http::handlers::status::show)?)
        .json(json!({}))
        .await
        .assert_too_many_requests()
        .assert_json_path("code", "rate_limited");

    let player = User::factory().create().await?;
    app.get(route!(app::http::handlers::status::show)?)
        .acting_as(&player)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_missing_csrf_token_gets_status_419_like_php(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let article = Article::factory().create().await?;

    app.post(route!(article_comments::store, &article)?)
        .acting_as(&player)
        .header("sec-fetch-site", "cross-site")
        .json(json!({ "comment": "Hello" }))
        .await
        .assert_status(419)
        .assert_json_path("code", "csrf_token_mismatch");

    app.post(route!(sessions::store)?)
        .header("sec-fetch-site", "cross-site")
        .json(json!({}))
        .await
        .assert_status(419);

    Ok(())
}

#[laravel::test]
async fn an_unknown_api_path_gets_the_not_found_code_for_every_method(app: Application) -> laravel::Result<()> {
    app.post("/api/v1/no-such-route")
        .json(json!({}))
        .await
        .assert_not_found()
        .assert_json_path("code", "not_found");

    Ok(())
}

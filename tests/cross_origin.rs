use app::http::handlers::csrf_cookies;
use app::models::User;
use laravel::http::Method;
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

const FRONTEND: &str = "https://frontend.example.com";

fn app_with_a_frontend() -> Application {
    app::testing::configure()
        .with_env("ATOM_CORS_ORIGINS", format!("{FRONTEND}, https://*.example.com"))
        .create()
}

#[laravel::test(app = app_with_a_frontend)]
async fn the_frontend_may_send_credentialed_requests(app: Application) -> laravel::Result<()> {
    app.request(Method::OPTIONS, "/login")
        .header("origin", FRONTEND)
        .header("access-control-request-method", "POST")
        .header("access-control-request-headers", "content-type,x-xsrf-token")
        .await
        .assert_successful()
        .assert_header("access-control-allow-origin", FRONTEND)
        .assert_header("access-control-allow-credentials", "true");

    app.get("/api/v1/status")
        .header("origin", FRONTEND)
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", FRONTEND)
        .assert_header("access-control-allow-credentials", "true")
        .assert_header("access-control-expose-headers", "retry-after");

    Ok(())
}

#[laravel::test(app = app_with_a_frontend)]
async fn other_origins_get_no_credentialed_access(app: Application) -> laravel::Result<()> {
    app.request(Method::OPTIONS, "/login")
        .header("origin", "https://unlisted.example.com")
        .header("access-control-request-method", "POST")
        .await
        .assert_header_missing("access-control-allow-origin");

    app.get("/sanctum/csrf-cookie")
        .header("origin", "https://unlisted.example.com")
        .await
        .assert_no_content()
        .assert_header_missing("access-control-allow-origin");

    Ok(())
}

#[laravel::test]
async fn no_origin_gets_credentialed_access_by_default(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/status")
        .header("origin", FRONTEND)
        .await
        .assert_ok()
        .assert_header_missing("access-control-allow-origin");

    Ok(())
}

#[laravel::test(app = app_with_a_frontend)]
async fn legacy_endpoints_allow_every_origin_without_credentials(app: Application) -> laravel::Result<()> {
    app.get("/api/online-count")
        .header("origin", "https://unlisted.example.com")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "*")
        .assert_header_missing("access-control-allow-credentials");

    app.request(Method::OPTIONS, "/api/online-count")
        .header("origin", "https://unlisted.example.com")
        .header("access-control-request-method", "GET")
        .await
        .assert_no_content()
        .assert_header("access-control-allow-origin", "*")
        .assert_header("access-control-allow-methods", "GET")
        .assert_header_missing("access-control-allow-credentials");

    Ok(())
}

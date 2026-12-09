use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::TokenMismatch;
use laravel::{Application, model};

use crate::config::proxies::Proxies;
use crate::http::middleware::{api_error_codes, api_throttle, legacy_cors};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .with_errors(|errors, _| {
            // The Nuxt themes fetch a new CSRF token only after a 419, the PHP status.
            errors.status::<TokenMismatch>(419);
        })
        .with_middleware(|middleware, config| {
            middleware.trust_proxies(config.section::<Proxies>().addresses());
            middleware.prepend(api_error_codes);
            middleware.append(legacy_cors);
            middleware.web(|web| {
                web.append(api_throttle);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}

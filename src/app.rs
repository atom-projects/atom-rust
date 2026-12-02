use laravel::foundation::ApplicationBuilder;
use laravel::{Application, model};

use crate::config::proxies::Proxies;
use crate::http::middleware::{api_error_codes, api_throttle, legacy_cors};
use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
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

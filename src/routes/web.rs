use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::{account, bootstrap, sessions, two_factor_challenges};
use crate::routes;

pub fn routes(route: &mut Router) {
    route.post("/login", sessions::store);
    route.post("/logout", sessions::destroy);
    route.post("/two-factor-challenge", two_factor_challenges::store);

    route.prefix("/api/v1").group(|route| {
        route.get("/bootstrap", bootstrap::show);

        route.middleware(Authenticate).group(|route| {
            route.get("/me", account::show);
        });
    });

    routes::platform::routes(route);
    routes::account::routes(route);
    routes::articles::routes(route);
    routes::community::routes(route);
    routes::shop::routes(route);
    routes::homes::routes(route);
    routes::support::routes(route);
    routes::tools::routes(route);
}

use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{account, bootstrap, csrf_cookies, fallback, sessions, two_factor_challenges};
use crate::http::middleware::{check_ban, force_staff_two_factor, guest, maintenance};
use crate::routes;

pub fn routes(route: &mut Router) {
    route
        .post("/login", sessions::store)
        .middleware((guest, check_ban, Throttle::per_minute(30).bucket("login")));
    route.post("/logout", sessions::destroy).middleware(Authenticate);
    route
        .post("/two-factor-challenge", two_factor_challenges::store)
        .middleware(guest);
    route.get("/sanctum/csrf-cookie", csrf_cookies::show);

    route.prefix("/api/v1").group(|route| {
        route.get("/bootstrap", bootstrap::show);

        route
            .middleware((Authenticate, maintenance, check_ban, force_staff_two_factor))
            .group(|route| {
                route.get("/me", account::show);
            });
    });

    routes::installation::routes(route);
    routes::platform::routes(route);
    routes::account::routes(route);
    routes::articles::routes(route);
    routes::community::routes(route);
    routes::shop::routes(route);
    routes::homes::routes(route);
    routes::support::routes(route);
    routes::tools::routes(route);

    route.any("/api/v1/{*path}", fallback::show);
    route.fallback(fallback::show);
}

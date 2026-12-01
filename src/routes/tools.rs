use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::badges;
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware((maintenance, check_ban, force_staff_two_factor, Authenticate))
        .group(|route| {
            route.get("/badges", badges::index);
            route
                .post("/badges", badges::store)
                .middleware(Throttle::per_minute(10));
        });
}

use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{applications, leaderboards, online_users, photos, rules, staff, teams, users};
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware(maintenance)
        .middleware(check_ban)
        .middleware(force_staff_two_factor)
        .group(|route| {
            route.get("/users/online", online_users::index);
            route.get("/users", users::index);
            route.get("/users/{user:username}", users::show);
            route.get("/rules", rules::index).without_middleware::<check_ban>();
        });

    route
        .prefix("/api/v1")
        .middleware((Authenticate, maintenance, check_ban, force_staff_two_factor))
        .group(|route| {
            route.get("/staff", staff::index);
            route.get("/teams", teams::index);
            route.get("/leaderboards", leaderboards::index);
            route.get("/photos", photos::index);
            route.get("/applications", applications::index);
            route.get("/applications/{website_open_position}", applications::show);
            route
                .post("/applications/{website_open_position}", applications::store)
                .middleware(Throttle::per_minute(10).bucket("applications"));
        });
}

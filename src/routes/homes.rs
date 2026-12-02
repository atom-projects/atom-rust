use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{home_shop, homes};
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware((maintenance, check_ban, force_staff_two_factor))
        .group(|route| {
            route.get("/homes/{user:username}", homes::show);
            route
                .get("/homes/{user:username}/widgets/{user_home_item}", homes::widgets::show)
                .scope_bindings();
        });

    route
        .prefix("/api/v1")
        .middleware((Authenticate, maintenance, check_ban, force_staff_two_factor))
        .group(|route| {
            route.get("/home-shop", home_shop::show);
            route.get("/homes/{user:username}/inventory", homes::inventory::index);
            route
                .put("/homes/{user:username}", homes::update)
                .middleware(Throttle::per_minute(10).bucket("home-updates"));
            route
                .post("/homes/{user:username}/purchases", homes::purchases::store)
                .middleware(Throttle::per_minute(30).bucket("home-purchases"));
            route
                .post("/homes/{user:username}/messages", homes::messages::store)
                .middleware(Throttle::per_minute(10).bucket("home-messages"));
            route
                .post("/homes/{user:username}/ratings", homes::ratings::store)
                .middleware(Throttle::per_minute(10).bucket("home-ratings"));
        });
}

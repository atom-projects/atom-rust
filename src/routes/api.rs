use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::hotel_api::{online_counts, online_users, user_searches, users};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(Throttle::per_minute(60).bucket("api")).group(|route| {
        route
            .get("/user/{username}", users::show)
            .middleware(Throttle::per_minute(50));
        route
            .get("/users/search", user_searches::index)
            .middleware(Throttle::per_minute(60));
        route
            .get("/online-users", online_users::index)
            .middleware(Throttle::per_minute(50));
        route
            .get("/online-count", online_counts::show)
            .middleware(Throttle::per_minute(50));
    });
}

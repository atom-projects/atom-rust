use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::avatar_images;
use crate::http::handlers::hotel_api::{online_counts, online_users, user_searches, users};
use crate::http::handlers::paypal_webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route
        .post("/paypal/webhook", paypal_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("api"));
    route
        .get("/avatar-image", avatar_images::show)
        .middleware(Throttle::per_minute(300).bucket("avatar-images"));

    route.middleware(Throttle::per_minute(60).bucket("api")).group(|route| {
        route
            .get("/user/{username}", users::show)
            .middleware(Throttle::per_minute(50).bucket("users"));
        route
            .get("/users/search", user_searches::index)
            .middleware(Throttle::per_minute(60).bucket("user-searches"));
        route
            .get("/online-users", online_users::index)
            .middleware(Throttle::per_minute(50).bucket("online-users"));
        route
            .get("/online-count", online_counts::show)
            .middleware(Throttle::per_minute(50).bucket("online-count"));
    });
}

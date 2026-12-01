use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::paypal_webhooks;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route
        .post("/paypal/webhook", paypal_webhooks::store)
        .middleware(Throttle::per_minute(60).bucket("api"));
}

use laravel::prelude::*;

use crate::http::handlers::{ban, status};

pub fn routes(route: &mut Router) {
    route.prefix("/api/v1").group(|route| {
        route.get("/status", status::show);
        route.get("/ban", ban::show);
    });
}

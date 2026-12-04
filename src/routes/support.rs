use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{help_center_categories, ticket_replies, ticket_statuses, tickets};
use crate::http::middleware::{force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1/support")
        .middleware((Authenticate, maintenance, force_staff_two_factor))
        .group(|route| {
            route.get("/", help_center_categories::index);
            route.get("/tickets", tickets::index);
            route
                .post("/tickets", tickets::store)
                .middleware(Throttle::per_minute(10).bucket("tickets"));
            route.get("/tickets/{ticket}", tickets::show);
            route.put("/tickets/{ticket}", tickets::update);
            route.delete("/tickets/{ticket}", tickets::destroy);
            route.post("/tickets/{ticket}/toggle-status", ticket_statuses::store);
            route
                .post("/tickets/{ticket}/replies", ticket_replies::store)
                .middleware(Throttle::per_minute(10).bucket("ticket-replies"));
            route.delete("/replies/{ticket_reply}", ticket_replies::destroy);
        });
}

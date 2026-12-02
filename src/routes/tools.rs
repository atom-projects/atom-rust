use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{badges, client_launches, logos, rare_values};
use crate::http::middleware::{check_ban, find_retros_vote, force_staff_two_factor, maintenance, vpn_checker};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware((Authenticate, maintenance, check_ban, force_staff_two_factor))
        .group(|route| {
            route.get("/badges", badges::index);
            route
                .post("/badges", badges::store)
                .middleware(Throttle::per_minute(10).bucket("badges"));
            route
                .post("/logo", logos::store)
                .middleware(Throttle::per_minute(10).bucket("logos"));
            route.get("/rare-values", rare_values::index);
            route.get("/rare-values/{rare_value}", rare_values::show);
            route.post("/client/launch", client_launches::store).middleware((
                find_retros_vote,
                vpn_checker,
                Throttle::per_minute(10).bucket("client-launches"),
            ));
        });
}

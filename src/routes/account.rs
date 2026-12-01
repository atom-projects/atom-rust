use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    account, account_passwords, account_sessions, referral_claims, two_factor_authentication, two_factor_confirmations,
};
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1/me")
        .middleware((maintenance, check_ban, force_staff_two_factor, Authenticate))
        .group(|route| {
            route.put("/account", account::update);
            route.put("/password", account_passwords::update);
            route.get("/sessions", account_sessions::index);
            route
                .post("/referral-claim", referral_claims::store)
                .middleware(Throttle::per_minute(5));
        });

    route
        .prefix("/api/v1")
        .middleware((maintenance, check_ban, Authenticate))
        .group(|route| {
            route.get("/me/two-factor", two_factor_authentication::show);
        });

    route
        .prefix("/user/settings")
        .middleware((
            Authenticate,
            maintenance,
            check_ban,
            Throttle::per_minute(6).bucket("two-factor-settings"),
        ))
        .group(|route| {
            route.post("/two-factor-authentication", two_factor_authentication::store);
            route.post("/two-factor-authentication/confirm", two_factor_confirmations::store);
            route.delete("/two-factor-authentication", two_factor_authentication::destroy);
        });
}

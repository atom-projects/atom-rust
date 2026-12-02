use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    account, account_passwords, account_sessions, password_confirmations, password_reset_links, password_resets,
    referral_claims, registrations, two_factor_authentication, two_factor_confirmations,
};
use crate::http::middleware::{check_ban, force_staff_two_factor, guest, maintenance};

pub fn routes(route: &mut Router) {
    route
        .middleware((
            guest,
            maintenance,
            check_ban,
            Throttle::per_minute(6).bucket("guest-account"),
        ))
        .group(|route| {
            route.post("/register", registrations::store);
            route.post("/forgot-password", password_reset_links::store);
            route.post("/reset-password/{token}", password_resets::store);
        });

    route
        .prefix("/api/v1/me")
        .middleware((Authenticate, maintenance, check_ban, force_staff_two_factor))
        .group(|route| {
            route.put("/account", account::update);
            route.put("/password", account_passwords::update);
            route.get("/sessions", account_sessions::index);
            route
                .post("/referral-claim", referral_claims::store)
                .middleware(Throttle::per_minute(5).bucket("referral-claims"));
        });

    route
        .prefix("/api/v1")
        .middleware((Authenticate, maintenance, check_ban))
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

    route
        .prefix("/user")
        .middleware((Authenticate, maintenance, check_ban))
        .group(|route| {
            route
                .post("/confirm-password", password_confirmations::store)
                .middleware(Throttle::per_minute(5).bucket("confirm-password"));
            route.get("/confirmed-password-status", password_confirmations::show);
        });
}

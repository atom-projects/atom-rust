use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{shop, shop_purchases, shop_vouchers};
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware((maintenance, check_ban, force_staff_two_factor, Authenticate))
        .group(|route| {
            route.get("/shop", shop::index);
            route
                .post("/shop/packages/{shop_package}/purchases", shop_purchases::store)
                .middleware(Throttle::per_minute(10));
            route.get("/shop/purchases", shop_purchases::index);
            route
                .post("/shop/vouchers", shop_vouchers::store)
                .middleware(Throttle::per_minute(5));
        });
}

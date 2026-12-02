use laravel::auth::Authenticate;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::http::handlers::{
    paypal_cancellations, paypal_checkouts, paypal_orders, paypal_returns, shop, shop_purchases, shop_vouchers,
};
use crate::http::middleware::{check_ban, force_staff_two_factor, maintenance};

pub fn routes(route: &mut Router) {
    route
        .prefix("/api/v1")
        .middleware((Authenticate, maintenance, check_ban, force_staff_two_factor))
        .group(|route| {
            route.get("/shop", shop::index);
            route
                .post("/shop/packages/{shop_package}/purchases", shop_purchases::store)
                .middleware(Throttle::per_minute(10).bucket("shop-purchases"));
            route.get("/shop/purchases", shop_purchases::index);
            route
                .post("/shop/vouchers", shop_vouchers::store)
                .middleware(Throttle::per_minute(5).bucket("shop-vouchers"));
            route
                .post("/shop/paypal/orders", paypal_orders::store)
                .middleware(Throttle::per_minute(10).bucket("paypal-orders"));
            route.get("/shop/paypal/orders/{order}", paypal_orders::show);
        });

    route.prefix("/paypal").middleware(Authenticate).group(|route| {
        route.post("/process-transaction", paypal_checkouts::store).middleware((
            maintenance,
            check_ban,
            force_staff_two_factor,
            Throttle::per_minute(10).bucket("paypal-checkouts"),
        ));
        route.get("/successful-transaction", paypal_returns::show);
        route.get("/cancelled-transaction", paypal_cancellations::show);
    });
}

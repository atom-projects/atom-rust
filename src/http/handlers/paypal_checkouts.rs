use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::paypal;
use crate::http::handlers::paypal_orders::TopUp;
use crate::http::handlers::paypal_returns::{PaymentStatus, result};
use crate::models::User;

pub async fn store(Authenticated(user): Authenticated<User>, Valid(top_up): Valid<TopUp>) -> laravel::Result<Redirect> {
    match paypal::create_order(&user, top_up.amount, None).await {
        Ok(order) => Ok(Redirect::to(order.approval_url)),
        Err(error) => {
            tracing::warn!(user_id = user.id, %error, "PayPal order creation failed.");

            result(None, PaymentStatus::Failed)
        }
    }
}

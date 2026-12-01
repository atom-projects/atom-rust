use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::actions::paypal;
use crate::http::handlers::paypal_returns::{PaymentStatus, PaypalReturn, owned_transaction, result};
use crate::models::User;

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(paypal_return): Query<PaypalReturn>,
) -> laravel::Result<Redirect> {
    let transaction = owned_transaction(&user, &paypal_return.token).await?;

    if let Some(transaction) = &transaction {
        paypal::cancel(transaction).await?;
    }

    result(
        transaction
            .as_ref()
            .map(|transaction| transaction.transaction_id.as_str()),
        PaymentStatus::Cancelled,
    )
}

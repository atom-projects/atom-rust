use laravel::auth::Authenticated;
use laravel::http::Created;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::Value;

use crate::actions::paypal;
use crate::actions::shop::idempotency::{self, Operation};
use crate::models::{PaypalTransaction, User};
use crate::support::Data;
use crate::support::dates::iso8601;

#[laravel::input]
#[validate(authenticated)]
pub struct TopUp {
    #[validate(required, min_value(1), max_value(250))]
    pub amount: i64,
}

#[derive(Serialize)]
struct TopUpRequest {
    amount: i64,
}

#[derive(Serialize)]
pub struct OrderStatus {
    id: String,
    status: Option<String>,
    amount_minor: u64,
    currency: String,
    credited_at: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<TopUp>,
) -> laravel::Result<Created<Data<Value>>> {
    let key = input.request().header("idempotency-key");
    let amount = input.amount;

    let order = idempotency::run_with_provider(
        &user,
        Operation::PaypalOrder,
        key,
        &TopUpRequest { amount },
        async |reference| {
            let order = paypal::create_order(&user, amount, Some(&reference)).await?;

            Ok(serde_json::to_value(order)?)
        },
    )
    .await
    .map_err(unavailable)?;

    Ok(Created(Data::new(order)))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(order): Params<String>,
) -> laravel::Result<Json<Data<OrderStatus>>> {
    let transaction = PaypalTransaction::query()
        .filter(PaypalTransaction::user_id.eq(user.id) & PaypalTransaction::transaction_id.eq(order))
        .first_or_fail()
        .await?;

    Ok(Json(Data::new(OrderStatus {
        status: transaction
            .status
            .and_then(|status| serde_json::to_value(status).ok())
            .and_then(|status| status.as_str().map(str::to_owned)),
        id: transaction.transaction_id,
        amount_minor: transaction.amount,
        currency: transaction.currency,
        credited_at: transaction.credited_at.map(iso8601),
    })))
}

// Client errors keep their own response; server failures show the PHP integration message...
fn unavailable(error: laravel::Error) -> laravel::Error {
    if error.status().is_client_error() {
        return error;
    }

    laravel::report(error);

    laravel::abort_with(503, "The integration could not complete this request.")
}

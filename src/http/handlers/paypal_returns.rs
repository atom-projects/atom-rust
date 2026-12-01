use laravel::auth::Authenticated;
use laravel::http::client::reqwest::Url;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::actions::paypal;
use crate::config::frontend::Frontend;
use crate::models::{PaypalTransaction, PaypalTransactionStatus, User};

#[laravel::query]
pub struct PaypalReturn {
    #[validate(max_length(255))]
    pub token: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaymentStatus {
    Completed,
    Pending,
    Cancelled,
    Failed,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(paypal_return): Query<PaypalReturn>,
) -> laravel::Result<Redirect> {
    let Some(transaction) = owned_transaction(&user, &paypal_return.token).await? else {
        return result(None, PaymentStatus::Failed);
    };
    let order = Some(transaction.transaction_id.as_str());

    if transaction.credited_at.is_some() || transaction.status == Some(PaypalTransactionStatus::Completed) {
        return result(order, PaymentStatus::Completed);
    }

    match paypal::capture(&transaction).await {
        Ok(true) => result(order, PaymentStatus::Completed),
        Ok(false) => result(order, PaymentStatus::Pending),
        Err(error) => {
            tracing::warn!(order_id = %transaction.transaction_id, %error, "PayPal capture could not be completed on return.");

            result(order, PaymentStatus::Pending)
        }
    }
}

pub async fn owned_transaction(user: &User, order: &str) -> laravel::Result<Option<PaypalTransaction>> {
    PaypalTransaction::query()
        .filter(PaypalTransaction::user_id.eq(user.id) & PaypalTransaction::transaction_id.eq(order))
        .first()
        .await
}

pub fn result(order: Option<&str>, status: PaymentStatus) -> laravel::Result<Redirect> {
    let config = laravel::config();
    let origin = config.section::<Frontend>().origin();
    let mut url = Url::parse(&format!("{origin}/shop")).map_err(|error| laravel::Error::msg(error.to_string()))?;

    {
        let mut query = url.query_pairs_mut();
        if let Some(order) = order {
            query.append_pair("order", order);
        }
        query.append_pair("payment_status", status.name());
    }

    let redirect = Redirect::to(url.to_string());
    let message = match status {
        PaymentStatus::Completed => return Ok(redirect.with("success", "Transaction successful")),
        PaymentStatus::Pending => "Your payment is still being verified. Your balance will update automatically.",
        PaymentStatus::Cancelled => "You have canceled the transaction",
        PaymentStatus::Failed => "Something went wrong, please try again later",
    };
    let mut errors = InvalidInput::new();
    errors.add("message", message);

    Ok(redirect.with_errors(errors))
}

impl PaymentStatus {
    fn name(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Pending => "pending",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

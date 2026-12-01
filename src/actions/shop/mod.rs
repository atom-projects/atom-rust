pub mod fulfillment;
pub mod idempotency;
pub mod purchases;
pub mod vouchers;

use laravel::errors::Status;

#[derive(Debug, thiserror::Error, Status)]
#[error("{0}")]
#[status(422)]
pub struct PurchaseRejected(pub String);

pub fn rejected(message: impl Into<String>) -> laravel::Error {
    PurchaseRejected(message.into()).into()
}

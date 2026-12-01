use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PaypalTransactionStatus {
    Created,
    LegacyCreated,
    Completed,
    Cancelled,
    Voided,
    Review,
}

#[model(table = "website_paypal_transactions")]
pub struct PaypalTransaction {
    pub id: u64,
    pub user_id: i32,
    pub transaction_id: String,
    pub capture_id: Option<String>,
    pub status: Option<PaypalTransactionStatus>,
    pub description: Option<String>,
    pub amount: u64,
    #[default]
    pub currency: String,
    pub credited_at: Option<Timestamp>,
    pub last_reconciled_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[factory(PaypalTransaction)]
pub struct PaypalTransactionFactory;

impl PaypalTransactionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PaypalTransaction> {
        create!(PaypalTransaction {
            user_id: 0,
            transaction_id: fake.unique().user_name(),
            status: PaypalTransactionStatus::Created,
            amount: 1000_u64,
            currency: "USD",
        })
    }
}

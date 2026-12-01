use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "website_api_idempotency_keys")]
pub struct ApiIdempotencyKey {
    pub id: u64,
    pub user_id: i32,
    pub operation: String,
    pub key_hash: String,
    pub request_hash: String,
    pub operation_reference: String,
    pub response: Option<serde_json::Value>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

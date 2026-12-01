use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "website_wordfilter")]
pub struct FilteredWord {
    pub id: u64,
    pub word: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

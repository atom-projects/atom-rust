use laravel::model::model;

#[model]
pub struct WebsiteLanguage {
    pub id: u64,
    pub country_code: String,
    pub language: String,
}

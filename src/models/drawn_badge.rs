use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "website_drawbadges")]
pub struct DrawnBadge {
    pub id: u64,
    pub user_id: i32,
    pub badge_path: String,
    pub badge_url: String,
    pub badge_name: String,
    pub badge_desc: String,
    #[default]
    pub published: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

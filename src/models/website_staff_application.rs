use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{User, WebsiteTeam};

#[model(table = "website_staff_applications")]
pub struct WebsiteStaffApplication {
    pub id: u64,
    pub application_key: Option<String>,
    pub user_id: i32,
    pub rank_id: Option<i32>,
    pub team_id: Option<u64>,
    pub content: String,
    #[default]
    pub status: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub team: BelongsTo<Option<WebsiteTeam>>,
}

impl WebsiteStaffApplication {
    pub fn key(kind: &str, user_id: i32, target_id: u64) -> String {
        format!("{kind}:{user_id}:{target_id}")
    }
}

#[factory(WebsiteStaffApplication)]
pub struct WebsiteStaffApplicationFactory;

impl WebsiteStaffApplicationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebsiteStaffApplication> {
        create!(WebsiteStaffApplication {
            user: User::factory(),
            content: fake.paragraph(),
        })
    }
}

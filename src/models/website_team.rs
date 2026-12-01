use laravel::model::{Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct WebsiteTeam {
    pub id: u64,
    pub rank_name: String,
    #[default]
    pub hidden_rank: bool,
    pub badge: Option<String>,
    pub job_description: Option<String>,
    #[default]
    pub staff_color: String,
    #[default]
    pub staff_background: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(foreign_key = "team_id")]
    pub users: HasMany<User>,
}

#[factory(WebsiteTeam)]
pub struct WebsiteTeamFactory;

impl WebsiteTeamFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebsiteTeam> {
        create!(WebsiteTeam {
            rank_name: fake.unique().name(),
            badge: "EVT",
            job_description: fake.sentence(),
        })
    }

    pub fn hidden(self) -> Self {
        self.state(|team, _| team.hidden_rank(true))
    }
}

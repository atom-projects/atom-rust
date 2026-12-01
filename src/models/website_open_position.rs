use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::models::{Role, WebsiteTeam};

#[model]
pub struct WebsiteOpenPosition {
    pub id: u64,
    #[default]
    pub position_kind: String,
    pub permission_id: Option<i32>,
    pub team_id: Option<u64>,
    pub description: String,
    pub apply_from: Option<Timestamp>,
    pub apply_to: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "permission_id")]
    pub permission: BelongsTo<Option<Role>>,
    #[belongs_to]
    pub team: BelongsTo<Option<WebsiteTeam>>,
}

impl WebsiteOpenPosition {
    pub fn can_apply() -> Condition {
        let now = laravel::now();

        (WebsiteOpenPosition::apply_from.is_null() | WebsiteOpenPosition::apply_from.le(&now))
            & (WebsiteOpenPosition::apply_to.is_null() | WebsiteOpenPosition::apply_to.gt(&now))
    }

    pub fn is_accepting_applications(&self) -> bool {
        let now = laravel::now().timestamp();

        self.apply_from.is_none_or(|from| from <= now) && self.apply_to.is_none_or(|to| to > now)
    }

    pub fn is_team(&self) -> bool {
        self.position_kind == "team"
    }
}

#[factory(WebsiteOpenPosition)]
pub struct WebsiteOpenPositionFactory;

impl WebsiteOpenPositionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebsiteOpenPosition> {
        create!(WebsiteOpenPosition {
            position_kind: "rank",
            permission: Role::factory().staff(),
            description: fake.sentence(),
            apply_from: laravel::now().minus(1.day()),
            apply_to: laravel::now().plus(1.day()),
        })
    }

    pub fn for_team(self) -> Self {
        self.state(|position, _| {
            position
                .position_kind("team")
                .permission_id(None::<i32>)
                .team(WebsiteTeam::factory())
        })
    }

    pub fn closed(self) -> Self {
        self.state(|position, _| position.apply_to(laravel::now().minus(1.minute())))
    }

    pub fn always_open(self) -> Self {
        self.state(|position, _| position.apply_from(None::<Timestamp>).apply_to(None::<Timestamp>))
    }
}

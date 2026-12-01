use laravel::db::Condition;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, join_row, model};
use laravel::time::civil::DateTime;

use crate::models::User;

#[model(table = "roles")]
pub struct Role {
    pub id: i32,
    pub slug: String,
    pub name: String,
    #[default]
    pub description: String,
    #[default]
    pub weight: i32,
    #[default]
    pub security_level: u8,
    #[default]
    pub badge_code: String,
    #[default]
    pub is_staff: bool,
    #[default]
    pub is_hidden: bool,

    #[belongs_to_many]
    pub users: BelongsToMany<User, UserRole>,
}

#[join_row(table = "user_roles")]
pub struct UserRole {
    pub expires_at: Option<DateTime>,
}

impl UserRole {
    pub fn is_active() -> Condition {
        UserRole::expires_at.is_null() | UserRole::expires_at.gt(laravel::now().datetime())
    }
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Role> {
        create!(Role {
            slug: fake.unique().slug(),
            name: fake.word(),
            description: fake.sentence(),
            badge_code: "ADM",
        })
    }

    pub fn staff(self) -> Self {
        self.state(|role, _| role.is_staff(true))
    }

    pub fn hidden(self) -> Self {
        self.state(|role, _| role.is_hidden(true))
    }
}

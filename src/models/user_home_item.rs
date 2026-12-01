use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{HomeItem, User};

#[model]
pub struct UserHomeItem {
    pub id: u64,
    pub user_id: i32,
    pub home_item_id: u64,
    #[default]
    pub x: i32,
    #[default]
    pub y: i32,
    #[default]
    pub z: i32,
    #[default]
    pub placed: bool,
    #[default]
    pub is_reversed: bool,
    pub extra_data: Option<String>,
    pub theme: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub home_item: BelongsTo<HomeItem>,
}

pub struct HomePolicy;

#[policy]
impl HomePolicy {
    pub fn update(user: &User, owner: &User) -> bool {
        user.id == owner.id
    }

    pub fn rate(user: &User, owner: &User) -> bool {
        Self::is_visitor(user, owner)
    }

    pub fn leave_message(user: &User, owner: &User) -> bool {
        Self::is_visitor(user, owner)
    }
}

impl HomePolicy {
    fn is_visitor(user: &User, owner: &User) -> bool {
        user.id != owner.id
    }
}

#[factory(UserHomeItem)]
pub struct UserHomeItemFactory;

impl UserHomeItemFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<UserHomeItem> {
        create!(UserHomeItem {
            user: User::factory(),
            home_item: HomeItem::factory(),
        })
    }

    pub fn placed(self) -> Self {
        self.state(|item, _| item.placed(true))
    }
}

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct UserHomeMessage {
    pub id: u64,
    pub user_id: i32,
    pub recipient_user_id: i32,
    pub content: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub recipient_user: BelongsTo<User>,
}

#[factory(UserHomeMessage)]
pub struct UserHomeMessageFactory;

impl UserHomeMessageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<UserHomeMessage> {
        create!(UserHomeMessage {
            user: User::factory(),
            recipient_user: User::factory(),
            content: fake.sentence(),
        })
    }
}

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use crate::models::User;

#[model]
pub struct UserHomeRating {
    pub id: u64,
    pub user_id: i32,
    pub rated_user_id: i32,
    pub rating: i32,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub rated_user: BelongsTo<User>,
}

#[factory(UserHomeRating)]
pub struct UserHomeRatingFactory;

impl UserHomeRatingFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<UserHomeRating> {
        create!(UserHomeRating {
            user: User::factory(),
            rated_user: User::factory(),
            rating: 5,
        })
    }
}

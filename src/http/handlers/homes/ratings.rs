use laravel::http::NoContent;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::{HomePolicy, User, UserHomeRating};

#[laravel::input]
#[validate(authorize(HomePolicy::rate, route("user")))]
pub struct Rate {
    #[validate(required, between(1, 5))]
    rating: i32,
}

pub async fn store(
    Authenticated(rater): Authenticated<User>,
    user: User,
    Valid(rate): Valid<Rate>,
) -> laravel::Result<NoContent> {
    UserHomeRating::update_or_create(
        UserHomeRating::rated_user_id.eq(user.id) & UserHomeRating::user_id.eq(rater.id),
        create!(UserHomeRating {
            rating: rate.rating,
            ..
        }),
    )
    .await?;

    Ok(NoContent)
}

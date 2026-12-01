use laravel::prelude::*;

use super::OwnedItem;
use crate::models::{HomePolicy, User, UserHomeItem};
use crate::support::Data;

pub async fn index(
    Authenticated(viewer): Authenticated<User>,
    user: User,
) -> laravel::Result<Json<Data<Vec<OwnedItem>>>> {
    viewer.authorize(HomePolicy::update, &user).await?;

    let items = UserHomeItem::query()
        .filter(UserHomeItem::user_id.eq(user.id) & UserHomeItem::placed.eq(false))
        .with(UserHomeItem::home_item)
        .order_by(UserHomeItem::id)
        .get()
        .await?;

    Ok(Json(Data::new(items.iter().map(OwnedItem::from).collect())))
}

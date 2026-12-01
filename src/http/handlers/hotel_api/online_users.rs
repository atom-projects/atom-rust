use laravel::prelude::*;
use laravel::{cache, db};

use super::HotelUser;
use crate::models::User;
use crate::support::Data;

const LIMIT: u64 = 50;
const CACHE_KEY: &str = "api_online_users:username,motto,look:50";

pub async fn index() -> laravel::Result<Json<Data<Vec<HotelUser>>>> {
    let users = cache::remember(CACHE_KEY, 30.seconds(), async || {
        let users = User::query()
            .filter(User::online.eq(true))
            .order_by(db::random())
            .limit(LIMIT)
            .get()
            .await?;

        Ok(users.into_iter().map(HotelUser::from).collect::<Vec<_>>())
    })
    .await?;

    Ok(Json(Data::new(users)))
}

use laravel::prelude::*;
use laravel::{cache, db};

use crate::models::{PublicUser, User};
use crate::support::Data;

const LIMIT: u64 = 50;
const CACHE_KEY: &str = "api_online_users:id,username,motto,look,online:50";

pub async fn index() -> laravel::Result<Json<Data<Vec<PublicUser>>>> {
    let users = cache::remember(CACHE_KEY, 30.seconds(), async || {
        let users = User::query()
            .filter(User::online.eq(true))
            .order_by(db::random())
            .limit(LIMIT)
            .get()
            .await?;

        Ok(users.iter().map(PublicUser::from).collect::<Vec<_>>())
    })
    .await?;

    Ok(Json(Data::new(users)))
}

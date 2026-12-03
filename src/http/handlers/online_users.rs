use laravel::cache;
use laravel::prelude::*;

use crate::models::{PublicUser, User};
use crate::support::Data;

const LIMIT: u64 = 50;
const CACHE_KEY: &str = "api_online_users:id,username,motto,look,online:50";

pub async fn index() -> laravel::Result<Json<Data<Vec<PublicUser>>>> {
    let users = cache::remember(CACHE_KEY, 30.seconds(), async || {
        let users = User::random_online(LIMIT).await?;

        Ok(users.iter().map(PublicUser::from).collect::<Vec<_>>())
    })
    .await?;

    Ok(Json(Data::new(users)))
}

use std::collections::HashMap;

use laravel::cache;
use laravel::db;
use laravel::prelude::*;

use crate::models::User;

const WEBSITE_CACHE_KEY: &str = "permissions:website";
const HOUSEKEEPING_CACHE_KEY: &str = "permissions:housekeeping";

pub async fn allows(user: &User, permission: &str) -> laravel::Result<bool> {
    let min_ranks: HashMap<String, Option<String>> = cache::remember(WEBSITE_CACHE_KEY, 1.minute(), async || {
        Ok(db::table("website_permissions")
            .select(["permission", "min_rank"])
            .get::<(String, Option<String>)>()
            .await?
            .into_iter()
            .collect())
    })
    .await?;

    let Some(min_rank) = min_ranks
        .get(permission)
        .cloned()
        .flatten()
        .and_then(|min_rank| min_rank.parse::<u32>().ok())
    else {
        return Ok(false);
    };

    Ok(user.current_rank().await? >= min_rank)
}

pub async fn allows_in_housekeeping(user: &User, permission: &str) -> laravel::Result<bool> {
    let min_ranks: HashMap<String, i32> = cache::remember(HOUSEKEEPING_CACHE_KEY, 1.minute(), async || {
        Ok(db::table("website_housekeeping_permissions")
            .select(["permission", "min_rank"])
            .get::<(String, i32)>()
            .await?
            .into_iter()
            .collect())
    })
    .await?;

    let Some(min_rank) = min_ranks.get(permission) else {
        return Ok(false);
    };

    Ok(i64::from(user.current_rank().await?) >= i64::from(*min_rank))
}

pub async fn forget() -> laravel::Result<()> {
    cache::forget(WEBSITE_CACHE_KEY).await?;
    cache::forget(HOUSEKEEPING_CACHE_KEY).await?;

    Ok(())
}

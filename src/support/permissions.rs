use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::cache;
use laravel::db;
use laravel::prelude::*;

use crate::models::User;

const WEBSITE_CACHE_KEY: &str = "permissions:website";
const HOUSEKEEPING_CACHE_KEY: &str = "permissions:housekeeping";

static GENERATION: AtomicU64 = AtomicU64::new(0);

pub async fn allows(user: &User, permission: &str) -> laravel::Result<bool> {
    let min_ranks = website_permissions(version()).await?;

    let Some(min_rank) = min_ranks
        .get(permission)
        .cloned()
        .flatten()
        .and_then(|min_rank| min_rank.parse::<u32>().ok())
    else {
        return Ok(false);
    };

    Ok(rank(user).await? >= min_rank)
}

pub async fn allows_in_housekeeping(user: &User, permission: &str) -> laravel::Result<bool> {
    let min_ranks = housekeeping_permissions(version()).await?;

    let Some(min_rank) = min_ranks.get(permission) else {
        return Ok(false);
    };

    Ok(i64::from(rank(user).await?) >= i64::from(*min_rank))
}

/// The player's rank for access checks, computed once per request. Code that changes a rank, such as
/// the shop, reads `User::current_rank` instead, so it never acts on an older value.
pub async fn rank(user: &User) -> laravel::Result<u32> {
    rank_of(user.id, version()).await
}

#[laravel::once]
async fn rank_of(user_id: i32, _version: (u64, i64)) -> laravel::Result<u32> {
    User::rank_of(user_id).await
}

#[laravel::once]
async fn website_permissions(_version: (u64, i64)) -> laravel::Result<Arc<HashMap<String, Option<String>>>> {
    let min_ranks = cache::remember(WEBSITE_CACHE_KEY, 1.minute(), async || {
        Ok(db::table("website_permissions")
            .select(["permission", "min_rank"])
            .get::<(String, Option<String>)>()
            .await?
            .into_iter()
            .collect::<HashMap<_, _>>())
    })
    .await?;

    Ok(Arc::new(min_ranks))
}

#[laravel::once]
async fn housekeeping_permissions(_version: (u64, i64)) -> laravel::Result<Arc<HashMap<String, i32>>> {
    let min_ranks = cache::remember(HOUSEKEEPING_CACHE_KEY, 1.minute(), async || {
        Ok(db::table("website_housekeeping_permissions")
            .select(["permission", "min_rank"])
            .get::<(String, i32)>()
            .await?
            .into_iter()
            .collect::<HashMap<_, _>>())
    })
    .await?;

    Ok(Arc::new(min_ranks))
}

pub async fn forget() -> laravel::Result<()> {
    GENERATION.fetch_add(1, Ordering::Relaxed);
    cache::forget(WEBSITE_CACHE_KEY).await?;
    cache::forget(HOUSEKEEPING_CACHE_KEY).await?;

    Ok(())
}

/// Part of the key of the values above, which a request reads once and then keeps. A `forget` and the
/// start of each minute change it, so a long-running context still sees changes as the shared cache does.
fn version() -> (u64, i64) {
    let minute = laravel::now().timestamp().as_second().div_euclid(60);

    (GENERATION.load(Ordering::Relaxed), minute)
}

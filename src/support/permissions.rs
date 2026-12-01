use laravel::db::{self, col};

use crate::models::User;

pub async fn allows(user: &User, permission: &str) -> laravel::Result<bool> {
    let min_rank: Option<Option<String>> = db::table("website_permissions")
        .filter(col("permission").eq(permission))
        .value("min_rank")
        .await?;

    Ok(min_rank
        .flatten()
        .and_then(|min_rank| min_rank.parse::<u32>().ok())
        .is_some_and(|min_rank| user.current_rank() >= min_rank))
}

pub async fn allows_in_housekeeping(user: &User, permission: &str) -> laravel::Result<bool> {
    let min_rank: Option<i32> = db::table("website_housekeeping_permissions")
        .filter(col("permission").eq(permission))
        .value("min_rank")
        .await?;

    Ok(min_rank.is_some_and(|min_rank| i64::from(user.current_rank()) >= i64::from(min_rank)))
}

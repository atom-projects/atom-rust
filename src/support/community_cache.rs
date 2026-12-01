use laravel::cache;
use laravel::time::ToSpan;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::models::Settings;

pub const STAFF_IDS: &str = "community.staff.ids";
pub const STAFF_POSITIONS_PRIVILEGED: &str = "community.staff.positions.privileged";
pub const STAFF_POSITIONS_PUBLIC: &str = "community.staff.positions.public";
pub const TEAMS: &str = "community.teams";

pub async fn remember<T, F, Fut>(settings: &Settings, key: &str, resolve: F) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<T>>,
{
    let minutes = settings
        .get("cache_timer")
        .and_then(|minutes| minutes.trim().parse::<i64>().ok())
        .unwrap_or(0);

    if !settings.is_enabled("enable_caching") || minutes <= 0 {
        return resolve().await;
    }

    cache::remember(key, minutes.minutes(), resolve).await
}

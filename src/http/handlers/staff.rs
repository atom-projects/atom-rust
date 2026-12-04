use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{PublicUser, Role, Settings, User, UserRole};
use crate::support::{Data, community_cache, permissions};

const STAFF_BACKGROUND: &str = "staff-bg.png";

#[derive(Deserialize, Serialize)]
pub struct StaffPosition {
    id: i32,
    name: String,
    badge: String,
    color: String,
    background: String,
    description: String,
    users: Vec<PublicUser>,
}

pub async fn index(Authenticated(viewer): Authenticated<User>) -> laravel::Result<Json<Data<Vec<StaffPosition>>>> {
    let settings = Settings::load().await?;
    let include_hidden =
        i64::from(permissions::rank(&viewer).await?) >= setting_number(&settings, "min_rank_to_see_hidden_staff");
    let key = if include_hidden {
        community_cache::STAFF_POSITIONS_PRIVILEGED
    } else {
        community_cache::STAFF_POSITIONS_PUBLIC
    };

    let positions = community_cache::remember(&settings, key, async || staff_positions(include_hidden).await).await?;

    Ok(Json(Data::new(positions)))
}

async fn staff_positions(include_hidden: bool) -> laravel::Result<Vec<StaffPosition>> {
    let roles = Role::query()
        .filter(Role::is_staff.eq(true))
        .when(!include_hidden, |query| query.filter(Role::is_hidden.eq(false)))
        .order_by(Role::weight.desc())
        .order_by(Role::id)
        .with(Role::users.query(move |users| {
            users
                .filter(UserRole::is_active())
                .when(!include_hidden, |users| users.filter(User::hidden_staff.eq(false)))
                .order_by(User::id)
        }))
        .get()
        .await?;

    Ok(roles
        .into_iter()
        .map(|role| StaffPosition {
            id: role.id,
            users: role.users.iter().map(|user| PublicUser::from(&**user)).collect(),
            name: role.name,
            badge: role.badge_code,
            color: String::new(),
            background: STAFF_BACKGROUND.to_owned(),
            description: role.description,
        })
        .collect())
}

fn setting_number(settings: &Settings, key: &str) -> i64 {
    settings
        .get(key)
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(0)
}

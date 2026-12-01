use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::models::{PublicUser, Settings, User, WebsiteTeam};
use crate::support::{Data, community_cache};

#[derive(Deserialize, Serialize)]
pub struct Team {
    id: u64,
    name: String,
    badge: Option<String>,
    color: String,
    background: String,
    description: Option<String>,
    users: Vec<PublicUser>,
}

pub async fn index() -> laravel::Result<Json<Data<Vec<Team>>>> {
    let settings = Settings::load().await?;

    let teams = community_cache::remember(&settings, community_cache::TEAMS, teams).await?;

    Ok(Json(Data::new(teams)))
}

async fn teams() -> laravel::Result<Vec<Team>> {
    let teams = WebsiteTeam::query()
        .filter(WebsiteTeam::hidden_rank.eq(false))
        .order_by(WebsiteTeam::id.desc())
        .with(WebsiteTeam::users.query(|users| users.order_by(User::id)))
        .get()
        .await?;

    Ok(teams
        .into_iter()
        .map(|team| Team {
            id: team.id,
            users: team.users.iter().map(PublicUser::from).collect(),
            name: team.rank_name,
            badge: team.badge,
            color: team.staff_color,
            background: team.staff_background,
            description: team.job_description,
        })
        .collect())
}

use std::collections::HashMap;

use laravel::db::sqlx::AssertSqlSafe;
use laravel::db::{self, col};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{PublicUser, Settings, User};
use crate::support::{Data, community_cache};

const LIMIT: u64 = 9;
const DUCKETS: i32 = 0;
const DIAMONDS: i32 = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaderboards {
    credits: Vec<Entry>,
    duckets: Vec<Entry>,
    diamonds: Vec<Entry>,
    most_online: Option<Vec<Entry>>,
    respects_received: Vec<Entry>,
    achievement_scores: Vec<Entry>,
}

#[derive(Serialize)]
pub struct Entry {
    user: PublicUser,
    value: i64,
}

type Ranking = Vec<(i32, i64)>;

pub async fn index() -> laravel::Result<Json<Data<Leaderboards>>> {
    let settings = Settings::load().await?;
    let staff = staff_ids(&settings).await?;

    let credits = top_credits(&staff).await?;
    let duckets = top_currency(DUCKETS, &staff).await?;
    let diamonds = top_currency(DIAMONDS, &staff).await?;
    let most_online = top_statistic("OnlineTime", &staff).await?;
    let respects_received = top_statistic("Respect", &staff).await?;
    let achievement_scores = top_statistic("AchievementScore", &staff).await?;

    let users = users_in([
        &credits,
        &duckets,
        &diamonds,
        &most_online,
        &respects_received,
        &achievement_scores,
    ])
    .await?;

    Ok(Json(Data::new(Leaderboards {
        credits: entries(credits, &users),
        duckets: entries(duckets, &users),
        diamonds: entries(diamonds, &users),
        most_online: Some(entries(most_online, &users)),
        respects_received: entries(respects_received, &users),
        achievement_scores: entries(achievement_scores, &users),
    })))
}

async fn staff_ids(settings: &Settings) -> laravel::Result<Vec<i32>> {
    let Some(min_rank) = settings
        .get("min_staff_rank")
        .and_then(|rank| rank.trim().parse::<u32>().ok())
    else {
        return Ok(Vec::new());
    };

    community_cache::remember(settings, community_cache::STAFF_IDS, async || {
        db::table("user_roles")
            .join("roles", col("roles.id").eq(col("user_roles.role_id")))
            .filter(col("roles.security_level").ge(min_rank))
            .filter(col("user_roles.expires_at").is_null() | db::raw!("user_roles.expires_at > UTC_TIMESTAMP(6)"))
            .distinct()
            .pluck("user_roles.user_id")
            .await
    })
    .await
}

async fn top_credits(staff: &[i32]) -> laravel::Result<Ranking> {
    db::table("users")
        .select(("id", db::raw!("CAST(COALESCE(credits, 0) AS SIGNED)").alias("value")))
        .filter(col("id").is_not_in(staff))
        .order_by(col("value").desc())
        .order_by("id")
        .limit(LIMIT)
        .get()
        .await
}

async fn top_currency(currency: i32, staff: &[i32]) -> laravel::Result<Ranking> {
    db::table("users")
        .left_join(
            "user_currencies",
            col("user_currencies.user_id").eq(col("users.id")) & col("user_currencies.type").eq(currency),
        )
        .select((
            "users.id",
            db::raw!("CAST(COALESCE(user_currencies.amount, 0) AS SIGNED)").alias("value"),
        ))
        .filter(col("users.id").is_not_in(staff))
        .order_by(col("value").desc())
        .order_by("users.id")
        .limit(LIMIT)
        .get()
        .await
}

async fn top_statistic(column: &'static str, staff: &[i32]) -> laravel::Result<Ranking> {
    db::table("user_statistics")
        .select((
            "id",
            db::raw!(AssertSqlSafe(format!("CAST(`{column}` AS SIGNED)"))).alias("value"),
        ))
        .filter(col("id").is_not_in(staff))
        .order_by(col(column).desc())
        .order_by("id")
        .limit(LIMIT)
        .get()
        .await
}

async fn users_in(rankings: [&Ranking; 6]) -> laravel::Result<HashMap<i32, User>> {
    let ids: Vec<i32> = rankings
        .iter()
        .flat_map(|ranking| ranking.iter().map(|(id, _)| *id))
        .collect();

    let users = User::query().filter(User::id.is_in(&ids)).get().await?;

    Ok(users.into_iter().map(|user| (user.id, user)).collect())
}

fn entries(ranking: Ranking, users: &HashMap<i32, User>) -> Vec<Entry> {
    ranking
        .into_iter()
        .filter_map(|(id, value)| {
            users.get(&id).map(|user| Entry {
                user: PublicUser::from(user),
                value,
            })
        })
        .collect()
}

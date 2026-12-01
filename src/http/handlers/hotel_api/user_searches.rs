use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::User;

const LIMIT: u64 = 8;

#[laravel::query]
pub struct UserSearch {
    q: Option<String>,
}

#[derive(Serialize)]
pub struct SearchResult {
    username: String,
    look: Option<String>,
}

pub async fn index(Query(search): Query<UserSearch>) -> laravel::Result<Json<Vec<SearchResult>>> {
    let term = search.q.as_deref().map(str::trim).unwrap_or_default();

    if term.chars().count() > 25 {
        invalid!(q => "The q field must not be greater than 25 characters.");
    }

    if term.chars().count() < 2 {
        return Ok(Json(Vec::new()));
    }

    let users = User::query()
        .filter(User::username.starts_with(term))
        .limit(LIMIT)
        .get()
        .await?
        .into_iter()
        .map(|user| SearchResult {
            username: user.username,
            look: user.look,
        })
        .collect();

    Ok(Json(users))
}

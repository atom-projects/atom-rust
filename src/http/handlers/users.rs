use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{PublicUser, User};
use crate::support::Data;

const SEARCH_LIMIT: u64 = 8;

#[laravel::query]
pub struct UserSearch {
    q: Option<String>,
}

#[derive(Serialize)]
pub struct SearchResult {
    username: String,
    look: Option<String>,
}

pub async fn index(Query(search): Query<UserSearch>) -> laravel::Result<Json<Data<Vec<SearchResult>>>> {
    let term = search.q.as_deref().map(str::trim).unwrap_or_default();

    if term.chars().count() > 25 {
        invalid!(q => "The q field must not be greater than 25 characters.");
    }

    if term.chars().count() < 2 {
        return Ok(Json(Data::new(Vec::new())));
    }

    let users = User::query()
        .filter(User::username.starts_with(term))
        .order_by(User::username)
        .limit(SEARCH_LIMIT)
        .get()
        .await?
        .into_iter()
        .map(|user| SearchResult {
            username: user.username,
            look: user.look,
        })
        .collect();

    Ok(Json(Data::new(users)))
}

pub async fn show(user: User) -> Json<Data<PublicUser>> {
    Json(Data::new(PublicUser::from(&user)))
}

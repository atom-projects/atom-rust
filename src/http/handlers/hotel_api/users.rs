use laravel::prelude::*;
use serde_json::json;

use super::HotelUser;
use crate::models::User;
use crate::support::Data;

pub async fn show(Params(username): Params<String>) -> laravel::Result<Response> {
    let user = User::query().filter(User::username.eq(username)).first().await?;

    Ok(match user {
        Some(user) => Json(Data::new(HotelUser::from(user))).into_response(),
        None => (StatusCode::NOT_FOUND, Json(json!({ "message": "User not found." }))).into_response(),
    })
}

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::User;
use crate::support::Data;

pub async fn show() -> laravel::Result<Json<Data<Value>>> {
    let count = User::query().filter(User::online.eq(true)).count().await?;

    Ok(Json(Data::new(json!({ "onlineCount": count }))))
}

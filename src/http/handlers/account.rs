use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{PublicUser, User};
use crate::support::Data;

#[derive(Serialize)]
pub struct Account {
    #[serde(flatten)]
    user: PublicUser,
    mail: Option<String>,
    balances: Balances,
}

#[derive(Serialize)]
pub struct Balances {
    credits: i32,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> Json<Data<Account>> {
    Json(Data::new(Account {
        user: PublicUser::from(&user),
        mail: user.mail.clone(),
        balances: Balances {
            credits: user.credits.unwrap_or_default(),
        },
    }))
}

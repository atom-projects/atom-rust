pub mod online_counts;
pub mod online_users;
pub mod user_searches;
pub mod users;

use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Deserialize, Serialize)]
pub struct HotelUser {
    username: String,
    motto: Option<String>,
    look: Option<String>,
}

impl From<User> for HotelUser {
    fn from(user: User) -> Self {
        Self {
            username: user.username,
            motto: user.motto,
            look: user.look,
        }
    }
}

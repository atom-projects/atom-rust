pub mod avatar_images;
pub mod community_cache;
pub mod currencies;
pub mod dates;
pub mod html;
pub mod installation;
pub mod locale;
pub mod money;
pub mod password_confirmation;
pub mod permissions;
pub mod php;
pub mod php_crypt;
pub mod php_values;
pub mod resource_collection;

use serde::Serialize;

#[derive(Serialize)]
pub struct Data<T> {
    data: T,
}

impl<T> Data<T> {
    pub fn new(data: T) -> Self {
        Self { data }
    }
}

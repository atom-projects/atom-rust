pub mod currencies;
pub mod permissions;
pub mod php_crypt;
pub mod php_values;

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

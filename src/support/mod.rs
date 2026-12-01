pub mod html;
pub mod installation;
pub mod locale;
pub mod paginated;
pub mod permissions;
pub mod php_crypt;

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

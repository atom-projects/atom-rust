use laravel::prelude::*;

pub async fn show() -> laravel::Result<Response> {
    laravel::abort!(501);
}

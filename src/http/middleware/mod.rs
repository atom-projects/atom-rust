mod find_retros;
mod ip_reputation;

pub use find_retros::find_retros_vote;
pub use ip_reputation::vpn_checker;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

#[middleware]
pub async fn maintenance(request: Request, next: Next) -> Response {
    next.run(request).await
}

#[middleware]
pub async fn check_ban(request: Request, next: Next) -> Response {
    next.run(request).await
}

#[middleware]
pub async fn force_staff_two_factor(request: Request, next: Next) -> Response {
    next.run(request).await
}

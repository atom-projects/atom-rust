use laravel::http::NoContent;
use laravel::prelude::*;

use crate::actions::installation;

pub async fn store(session: Session) -> laravel::Result<NoContent> {
    installation::complete().await?;
    session.forget("installer");

    Ok(NoContent)
}

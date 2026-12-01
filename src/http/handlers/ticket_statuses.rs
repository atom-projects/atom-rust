use laravel::http::NoContent;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Ticket, TicketPolicy, User};

pub async fn store(Authenticated(user): Authenticated<User>, mut ticket: Ticket) -> laravel::Result<NoContent> {
    user.authorize(TicketPolicy::update, &ticket).await?;

    let open = !ticket.open;
    update!(ticket { open }).await?;

    Ok(NoContent)
}

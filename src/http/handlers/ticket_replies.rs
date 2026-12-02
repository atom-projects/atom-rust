use laravel::http::{Created, NoContent};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Ticket, TicketPolicy, TicketReply, TicketReplyPolicy, User};
use crate::support::Data;

/// A ticket page loads every reply, so the number of replies stays small.
const MAX_REPLIES: u64 = 100;

#[laravel::input]
#[validate(authenticated)]
pub struct ReplyForm {
    #[validate(required, min_length(10), max_length(65000))]
    pub content: String,
}

#[derive(Serialize)]
pub struct StoredReply {
    id: u64,
    content: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    ticket: Ticket,
    Valid(form): Valid<ReplyForm>,
) -> laravel::Result<Created<Data<StoredReply>>> {
    user.authorize(TicketPolicy::reply, &ticket).await?;

    let replies = TicketReply::query()
        .filter(TicketReply::ticket_id.eq(ticket.id))
        .count()
        .await?;
    if replies >= MAX_REPLIES {
        invalid!(content => "This ticket has reached the maximum number of replies.");
    }

    let reply = create!(TicketReply {
        ticket: &ticket,
        user: &user,
        content: form.content,
    })
    .await?;

    Ok(Created(Data::new(StoredReply {
        id: reply.id,
        content: reply.content,
    })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, reply: TicketReply) -> laravel::Result<NoContent> {
    user.authorize(TicketReplyPolicy::delete, &reply).await?;

    reply.delete().await?;

    Ok(NoContent)
}

use laravel::http::{Created, NoContent};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{HelpCenterCategory, PublicUser, Ticket, TicketPolicy, TicketReply, TicketReplyPolicy, User};
use crate::support::Data;
use crate::support::resource_collection::ResourceCollection;

#[laravel::input(fills = Ticket)]
#[validate(authenticated)]
pub struct TicketForm {
    #[validate(required, exists(HelpCenterCategory::id))]
    pub category_id: u64,
    #[validate(required, min_length(10), max_length(255))]
    pub title: String,
    #[validate(required, min_length(10), max_length(65000))]
    pub content: String,
}

#[laravel::query]
pub struct TicketFilters {
    all: Option<String>,
    open: Option<String>,
}

#[derive(Serialize)]
pub struct TicketData {
    id: u64,
    category_id: Option<u64>,
    title: String,
    content: String,
    open: bool,
    can_delete: bool,
    author: Option<PublicUser>,
    created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    replies: Option<Vec<ReplyData>>,
}

#[derive(Serialize)]
pub struct ReplyData {
    id: u64,
    content: String,
    can_delete: bool,
    created_at: Option<String>,
    author: Option<PublicUser>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<TicketFilters>,
) -> laravel::Result<Json<ResourceCollection<TicketData>>> {
    let all = filters.all.as_deref().is_some_and(is_truthy);

    if all {
        user.authorize(TicketPolicy::view_any, ()).await?;
    }

    let tickets = Ticket::query()
        .filter((!all).then(|| Ticket::user_id.eq(user.id)))
        .filter(filters.open.as_deref().map(|open| Ticket::open.eq(is_truthy(open))))
        .order_by(Ticket::open)
        .order_by(Ticket::id.desc())
        .with(Ticket::user)
        .paginate(15)
        .await?;

    let mut can_delete = Vec::with_capacity(tickets.items().len());
    for ticket in tickets.items() {
        can_delete.push(user.can(TicketPolicy::delete, ticket).await?);
    }
    let mut can_delete = can_delete.into_iter();

    let tickets = tickets.map(|ticket| TicketData::new(ticket, can_delete.next().unwrap_or_default(), None));

    Ok(Json(ResourceCollection::new(tickets)?))
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
) -> laravel::Result<Json<Data<TicketData>>> {
    user.authorize(TicketPolicy::view, &ticket).await?;

    ticket
        .load((
            Ticket::user,
            Ticket::replies
                .query(|replies| replies.order_by(TicketReply::id))
                .with(TicketReply::user),
        ))
        .await?;

    let mut replies = Vec::with_capacity(ticket.replies.len());
    for reply in ticket.replies.iter() {
        let can_delete = user.can(TicketReplyPolicy::delete, reply).await?;
        replies.push(ReplyData::new(reply, can_delete));
    }

    let can_delete = user.can(TicketPolicy::delete, &ticket).await?;

    Ok(Json(Data::new(TicketData::new(ticket, can_delete, Some(replies)))))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<TicketForm>,
) -> laravel::Result<Created<Data<TicketData>>> {
    let mut ticket = create!(Ticket { user: &user, ..form }).await?;
    ticket.load(Ticket::user).await?;

    let can_delete = user.can(TicketPolicy::delete, &ticket).await?;

    Ok(Created(Data::new(TicketData::new(ticket, can_delete, None))))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut ticket: Ticket,
    Valid(form): Valid<TicketForm>,
) -> laravel::Result<NoContent> {
    user.authorize(TicketPolicy::update, &ticket).await?;

    update!(ticket { ..form }).await?;

    Ok(NoContent)
}

pub async fn destroy(Authenticated(user): Authenticated<User>, ticket: Ticket) -> laravel::Result<NoContent> {
    user.authorize(TicketPolicy::delete, &ticket).await?;

    ticket.delete().await?;

    Ok(NoContent)
}

impl TicketData {
    fn new(ticket: Ticket, can_delete: bool, replies: Option<Vec<ReplyData>>) -> Self {
        Self {
            author: ticket.user.try_loaded().and_then(Option::as_ref).map(PublicUser::from),
            id: ticket.id,
            category_id: ticket.category_id,
            title: ticket.title,
            content: ticket.content,
            open: ticket.open,
            can_delete,
            created_at: ticket.created_at.as_ref().map(iso8601),
            replies,
        }
    }
}

impl ReplyData {
    fn new(reply: &TicketReply, can_delete: bool) -> Self {
        Self {
            id: reply.id,
            content: reply.content.clone(),
            can_delete,
            created_at: reply.created_at.as_ref().map(iso8601),
            author: reply.user.try_loaded().map(PublicUser::from),
        }
    }
}

fn iso8601(timestamp: &Timestamp) -> String {
    timestamp.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

fn is_truthy(value: &str) -> bool {
    ["1", "true", "on", "yes"].contains(&value.to_ascii_lowercase().as_str())
}

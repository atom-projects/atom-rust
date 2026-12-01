use laravel::auth::policy;
use laravel::model::{BelongsTo, Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Ticket, User};
use crate::support::{html, permissions};

#[model(table = "website_help_center_ticket_replies", hooks)]
pub struct TicketReply {
    pub id: u64,
    pub ticket_id: u64,
    pub user_id: i32,
    pub content: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub ticket: BelongsTo<Ticket>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Hooks for TicketReply {
    async fn creating(reply: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(content) = reply.get(TicketReply::content).map(|content| html::purify(content)) {
            reply.set(TicketReply::content, content);
        }

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(TicketReply::content) {
            self.content = html::purify(&self.content);
        }

        Ok(())
    }
}

pub struct TicketReplyPolicy;

#[policy]
impl TicketReplyPolicy {
    pub async fn delete(user: &User, reply: &TicketReply) -> laravel::Result<bool> {
        Ok(reply.user_id == user.id || permissions::allows(user, "delete_website_ticket_replies").await?)
    }
}

#[factory(TicketReply)]
pub struct TicketReplyFactory;

impl TicketReplyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<TicketReply> {
        create!(TicketReply {
            ticket: Ticket::factory(),
            user: User::factory(),
            content: fake.paragraph(),
        })
    }
}

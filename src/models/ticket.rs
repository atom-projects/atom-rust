use laravel::auth::policy;
use laravel::model::{BelongsTo, Changes, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{HelpCenterCategory, TicketReply, User};
use crate::support::{html, permissions};

#[model(table = "website_help_center_tickets", hooks)]
pub struct Ticket {
    pub id: u64,
    pub user_id: Option<i32>,
    pub category_id: Option<u64>,
    pub title: String,
    pub content: String,
    #[default]
    pub open: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub category: BelongsTo<Option<HelpCenterCategory>>,
    #[has_many]
    pub replies: HasMany<TicketReply>,
}

impl Ticket {
    pub fn is_owned_by(&self, user: &User) -> bool {
        self.user_id == Some(user.id)
    }
}

impl Hooks for Ticket {
    async fn creating(ticket: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(content) = ticket.get(Ticket::content).map(|content| html::purify(content)) {
            ticket.set(Ticket::content, content);
        }

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Ticket::content) {
            self.content = html::purify(&self.content);
        }

        Ok(())
    }
}

pub struct TicketPolicy;

#[policy]
impl TicketPolicy {
    pub async fn view_any(user: &User) -> laravel::Result<bool> {
        permissions::allows(user, "manage_website_tickets").await
    }

    pub async fn view(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        Self::manages(user, ticket).await
    }

    pub async fn update(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        Self::manages(user, ticket).await
    }

    pub async fn delete(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        Ok(ticket.is_owned_by(user) || permissions::allows(user, "delete_website_tickets").await?)
    }

    pub async fn reply(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        Ok(ticket.open && Self::manages(user, ticket).await?)
    }
}

impl TicketPolicy {
    async fn manages(user: &User, ticket: &Ticket) -> laravel::Result<bool> {
        Ok(ticket.is_owned_by(user) || permissions::allows(user, "manage_website_tickets").await?)
    }
}

#[factory(Ticket)]
pub struct TicketFactory;

impl TicketFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ticket> {
        create!(Ticket {
            user: User::factory(),
            category: HelpCenterCategory::factory(),
            title: fake.sentence(),
            content: fake.paragraph(),
        })
    }

    pub fn closed(self) -> Self {
        self.state(|ticket, _| ticket.open(false))
    }
}

use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct WebsiteMaintenanceTask {
    pub id: u64,
    pub user_id: Option<i32>,
    pub task: String,
    #[default]
    pub completed: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

#[factory(WebsiteMaintenanceTask)]
pub struct WebsiteMaintenanceTaskFactory;

impl WebsiteMaintenanceTaskFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebsiteMaintenanceTask> {
        create!(WebsiteMaintenanceTask { task: fake.sentence() })
    }

    pub fn completed(self) -> Self {
        self.state(|task, _| task.completed(true))
    }
}

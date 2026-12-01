use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct HomeCategory {
    pub id: u64,
    #[default]
    pub order: i32,
    pub name: String,
    pub icon: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[factory(HomeCategory)]
pub struct HomeCategoryFactory;

impl HomeCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<HomeCategory> {
        create!(HomeCategory { name: fake.word() })
    }
}

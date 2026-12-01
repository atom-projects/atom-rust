use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model(table = "website_rare_value_categories")]
pub struct RareValueCategory {
    pub id: u64,
    pub name: String,
    pub badge: String,
    #[default]
    pub priority: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model(table = "website_rare_values")]
pub struct RareValue {
    pub id: u64,
    pub category_id: u64,
    pub item_id: Option<i32>,
    pub name: String,
    pub credit_value: Option<String>,
    pub currency_value: Option<String>,
    #[default]
    pub currency_type: String,
    pub furniture_icon: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub category: BelongsTo<RareValueCategory>,
}

#[factory(RareValueCategory)]
pub struct RareValueCategoryFactory;

impl RareValueCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RareValueCategory> {
        create!(RareValueCategory {
            name: fake.unique().word(),
            badge: "LTD",
        })
    }
}

#[factory(RareValue)]
pub struct RareValueFactory;

impl RareValueFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<RareValue> {
        create!(RareValue {
            category: RareValueCategory::factory(),
            name: fake.word(),
            furniture_icon: "chair.png",
        })
    }
}

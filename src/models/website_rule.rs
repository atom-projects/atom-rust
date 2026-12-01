use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model]
pub struct WebsiteRuleCategory {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub badge: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(foreign_key = "category_id")]
    pub rules: HasMany<WebsiteRule>,
}

#[model]
pub struct WebsiteRule {
    pub id: u64,
    pub category_id: Option<u64>,
    pub paragraph: String,
    pub rule: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "category_id")]
    pub category: BelongsTo<Option<WebsiteRuleCategory>>,
}

#[factory(WebsiteRuleCategory)]
pub struct WebsiteRuleCategoryFactory;

impl WebsiteRuleCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebsiteRuleCategory> {
        create!(WebsiteRuleCategory {
            name: fake.unique().name(),
            description: fake.sentence(),
            badge: "FR17A",
        })
    }
}

#[factory(WebsiteRule)]
pub struct WebsiteRuleFactory;

impl WebsiteRuleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<WebsiteRule> {
        create!(WebsiteRule {
            category: WebsiteRuleCategory::factory(),
            paragraph: "1.1",
            rule: fake.sentence(),
        })
    }
}

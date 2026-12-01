use laravel::model::{Faker, IntoCreate, create, factory, model};

#[model(table = "website_help_center_categories")]
pub struct HelpCenterCategory {
    pub id: u64,
    pub name: String,
    pub content: String,
    #[default]
    pub position: u32,
    pub image_url: Option<String>,
    pub button_text: Option<String>,
    pub button_url: Option<String>,
    #[default]
    pub button_color: String,
    #[default]
    pub button_border_color: String,
    #[default]
    pub small_box: bool,
}

#[factory(HelpCenterCategory)]
pub struct HelpCenterCategoryFactory;

impl HelpCenterCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<HelpCenterCategory> {
        create!(HelpCenterCategory {
            name: fake.unique().slug(),
            content: fake.paragraph(),
        })
    }
}

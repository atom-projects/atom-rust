use laravel::model::{Faker, IntoCreate, MorphKey, MorphedByMany, create, factory, join_row, model, morph};
use laravel::time::Timestamp;

use crate::models::Article;

#[morph]
pub enum Taggable {
    Article(Article),
}

#[join_row(table = "taggables")]
pub struct Tagging {
    pub taggable: MorphKey<Taggable>,
}

#[model]
pub struct Tag {
    pub id: u64,
    pub name: String,
    pub background_color: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[morphed_by_many(Tagging::taggable)]
    pub articles: MorphedByMany<Article>,
}

#[factory(Tag)]
pub struct TagFactory;

impl TagFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tag> {
        create!(Tag {
            name: fake.word(),
            background_color: "#1f2937",
        })
    }
}

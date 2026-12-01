use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use crate::models::{Article, User};

pub const REACTIONS: [&str; 29] = [
    "bad",
    "crying",
    "good",
    "happy",
    "taut",
    "impatient",
    "inlove",
    "laugh",
    "proud",
    "wow",
    "shameful",
    "shameless",
    "sleeping",
    "smile",
    "tongue",
    "wink",
    "disgusted",
    "angry",
    "lgbt",
    "heart2",
    "bobba",
    "poop",
    "like",
    "unlike",
    "fire",
    "eyes",
    "crown",
    "star",
    "heart",
];

#[model(table = "website_article_reactions")]
pub struct ArticleReaction {
    pub id: u64,
    pub user_id: i32,
    pub article_id: u64,
    pub reaction: String,
    #[default]
    pub active: bool,

    #[belongs_to]
    pub article: BelongsTo<Article>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl ArticleReaction {
    pub fn is_known(reaction: &str) -> bool {
        REACTIONS.contains(&reaction)
    }
}

#[factory(ArticleReaction)]
pub struct ArticleReactionFactory;

impl ArticleReactionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ArticleReaction> {
        create!(ArticleReaction {
            article: Article::factory(),
            user: User::factory(),
            reaction: *fake.pick(&REACTIONS),
        })
    }
}

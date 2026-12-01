use laravel::auth::policy;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Article, User};
use crate::support::permissions;

#[model(table = "website_article_comments")]
pub struct ArticleComment {
    pub id: u64,
    pub article_id: u64,
    pub user_id: i32,
    pub comment: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub article: BelongsTo<Article>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

pub struct ArticleCommentPolicy;

#[policy]
impl ArticleCommentPolicy {
    pub async fn delete(user: &User, comment: &ArticleComment) -> laravel::Result<bool> {
        Ok(comment.user_id == user.id || permissions::allows(user, "delete_article_comments").await?)
    }
}

#[factory(ArticleComment)]
pub struct ArticleCommentFactory;

impl ArticleCommentFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ArticleComment> {
        create!(ArticleComment {
            article: Article::factory(),
            user: User::factory(),
            comment: fake.sentence(),
        })
    }
}

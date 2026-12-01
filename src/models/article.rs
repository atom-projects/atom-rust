use laravel::model::{
    BelongsTo, Changes, Draft, Faker, HasMany, Hooks, IntoCreate, MorphToMany, create, factory, model,
};
use laravel::time::Timestamp;

use crate::models::{ArticleComment, ArticleReaction, Settings, Tag, Tagging, User};
use crate::support::html;

#[model(table = "website_articles", morph = "App\\Models\\Articles\\WebsiteArticle", hooks)]
pub struct Article {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub short_story: String,
    pub full_story: String,
    pub user_id: Option<i32>,
    pub image: String,
    #[default]
    pub can_comment: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub comments: HasMany<ArticleComment>,
    #[has_many(filter = ArticleReaction::active.eq(true))]
    pub reactions: HasMany<ArticleReaction>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
}

impl Article {
    pub fn is_trashed(&self) -> bool {
        self.deleted_at.is_some()
    }

    pub async fn has_reached_comment_limit(&self, user: &User) -> laravel::Result<bool> {
        let limit: u64 = Settings::load()
            .await?
            .get("max_comment_per_article")
            .and_then(|limit| limit.trim().parse().ok())
            .unwrap_or(0);
        let posted = self
            .comments()
            .filter(ArticleComment::user_id.eq(user.id))
            .count()
            .await?;

        Ok(posted >= limit)
    }
}

impl Hooks for Article {
    async fn creating(article: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(clean) = article.get(Article::full_story).map(|story| html::purify(story)) {
            article.set(Article::full_story, clean);
        }

        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Article::full_story) {
            self.full_story = html::purify(&self.full_story);
        }

        Ok(())
    }
}

#[factory(Article)]
pub struct ArticleFactory;

impl ArticleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Article> {
        create!(Article {
            user: User::factory(),
            slug: fake.unique().slug(),
            title: fake.sentence(),
            short_story: fake.sentence(),
            full_story: format!("<p>{}</p>", fake.sentence()),
            image: "",
        })
    }

    pub fn without_author(self) -> Self {
        self.state(|article, _| article.user_id(None::<i32>))
    }

    pub fn locked(self) -> Self {
        self.state(|article, _| article.can_comment(false))
    }

    pub fn trashed(self) -> Self {
        self.state(|article, _| article.deleted_at(laravel::now()))
    }
}

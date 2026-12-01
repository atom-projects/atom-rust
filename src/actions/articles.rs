use laravel::db::{self, Builder};
use laravel::model::{create, row, update};
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::models::{Article, ArticleComment, ArticleReaction, Settings, User};

pub async fn post_comment(user: &User, article: &Article, comment: &str) -> laravel::Result<ArticleComment> {
    hit_interaction_limit(user, "comments", 10).await?;

    db::transaction_with_attempts(3, async |_| {
        let article = Article::query()
            .filter(Article::id.eq(article.id) & Article::deleted_at.is_null())
            .lock_for_update()
            .first_or_fail()
            .await?;

        if article.has_reached_comment_limit(user).await? {
            let settings = Settings::load().await?;
            let limit = settings.get("max_comment_per_article").unwrap_or_default();

            invalid!(comment => format!("You can only comment {limit} times per article"));
        }

        if !article.can_comment {
            invalid!(comment => "This article has been locked from receiving comments");
        }

        create!(article.comments() { user, comment }).await
    })
    .await
}

pub async fn toggle_reaction(user: &User, article: &Article, reaction: &str) -> laravel::Result<bool> {
    hit_interaction_limit(user, "reactions", 30).await?;

    let mut record = match reaction_of(user, article, reaction).first().await? {
        Some(record) => record,
        None => match create!(ArticleReaction {
            article,
            user,
            reaction,
            active: true
        })
        .await
        {
            Ok(record) => return Ok(record.active),
            Err(error) if db::is_unique_violation(&error) => {
                reaction_of(user, article, reaction).first_or_fail().await?
            }
            Err(error) => return Err(error),
        },
    };

    let active = !record.active;
    update!(record { active }).await?;

    Ok(record.active)
}

pub async fn set_reaction(user: &User, article: &Article, reaction: &str, active: bool) -> laravel::Result<()> {
    if !ArticleReaction::is_known(reaction) {
        invalid!(reaction => "The selected reaction is invalid.");
    }

    hit_interaction_limit(user, "reactions", 30).await?;

    ArticleReaction::upsert(
        [row!(ArticleReaction {
            article,
            user,
            reaction,
            active
        })],
        (
            ArticleReaction::article_id,
            ArticleReaction::user_id,
            ArticleReaction::reaction,
        ),
        [ArticleReaction::active],
    )
    .await?;

    Ok(())
}

fn reaction_of(user: &User, article: &Article, reaction: &str) -> Builder<ArticleReaction> {
    ArticleReaction::query()
        .filter(ArticleReaction::article_id.eq(article.id))
        .filter(ArticleReaction::user_id.eq(user.id))
        .filter(ArticleReaction::reaction.eq(reaction))
}

async fn hit_interaction_limit(user: &User, interaction: &str, per_minute: u32) -> laravel::Result<()> {
    let key = format!("article-interactions:{interaction}:{}", user.id);

    rate_limit::attempt(&key, Limit::per_minute(per_minute)).await??;

    Ok(())
}

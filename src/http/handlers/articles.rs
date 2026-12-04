use std::collections::BTreeMap;

use laravel::auth::Auth;
use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::url;
use serde::Serialize;

use crate::models::{Article, PublicUser, User};
use crate::support::resource_collection::ResourceCollection;

#[derive(Serialize)]
pub struct ArticleResource {
    id: u64,
    slug: String,
    title: String,
    short_story: String,
    full_story: String,
    image: Option<String>,
    can_comment: bool,
    created_at: Option<String>,
    author: Option<PublicUser>,
}

#[derive(Serialize)]
pub struct ArticlePage {
    data: ArticleResource,
    author_display: AuthorDisplay,
    can_post_comment: bool,
    reaction_users: BTreeMap<String, Vec<String>>,
    reactions: BTreeMap<String, usize>,
    my_reactions: Vec<String>,
}

#[derive(Serialize)]
pub struct AuthorDisplay {
    rank_name: String,
    background_url: String,
}

pub async fn index() -> laravel::Result<Json<ResourceCollection<ArticleResource>>> {
    let articles = Article::query()
        .filter(Article::deleted_at.is_null())
        .with(Article::user)
        .order_by(Article::id.desc())
        .paginate(8)
        .await?
        .map(ArticleResource::from);

    Ok(Json(ResourceCollection::new(articles)?))
}

pub async fn show(auth: Auth<User>, mut article: Article) -> laravel::Result<Json<ArticlePage>> {
    laravel::abort_if(article.is_trashed(), 404)?;

    article.load(Article::user).await?;
    let viewer = auth.user().await?;

    let mut reaction_users: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut my_reactions = Vec::new();
    for (reaction, user_id, username) in reactions(&article).await? {
        if viewer.as_ref().is_some_and(|viewer| viewer.id == user_id) {
            my_reactions.push(reaction.clone());
        }

        reaction_users.entry(reaction).or_default().push(username);
    }

    Ok(Json(ArticlePage {
        author_display: author_display(&article).await?,
        can_post_comment: can_post_comment(viewer.as_ref(), &article).await?,
        reactions: reaction_users
            .iter()
            .map(|(reaction, users)| (reaction.clone(), users.len()))
            .collect(),
        reaction_users,
        my_reactions,
        data: ArticleResource::from(article),
    }))
}

/// Each active reaction with the reacting player's ID and username, oldest first. A popular article has
/// thousands, so this reads only these three columns instead of every player's full row.
async fn reactions(article: &Article) -> laravel::Result<Vec<(String, i32, String)>> {
    db::table("website_article_reactions")
        .join("users", col("users.id").eq(col("website_article_reactions.user_id")))
        .select([
            "website_article_reactions.reaction",
            "website_article_reactions.user_id",
            "users.username",
        ])
        .filter(
            col("website_article_reactions.article_id").eq(article.id)
                & col("website_article_reactions.active").eq(true),
        )
        .order_by(col("website_article_reactions.id"))
        .get()
        .await
}

async fn author_display(article: &Article) -> laravel::Result<AuthorDisplay> {
    let rank_name = match &*article.user {
        Some(author) if !author.hidden_staff => highest_role_name(author).await?,
        _ => None,
    };

    Ok(AuthorDisplay {
        rank_name: rank_name.unwrap_or_else(|| "Member".to_owned()),
        background_url: url::to("/assets/images/staff-bg.png"),
    })
}

async fn highest_role_name(user: &User) -> laravel::Result<Option<String>> {
    db::table("user_roles")
        .join("roles", col("roles.id").eq(col("user_roles.role_id")))
        .filter(col("user_roles.user_id").eq(user.id))
        .filter(col("user_roles.expires_at").is_null() | db::raw!("user_roles.expires_at > UTC_TIMESTAMP(6)"))
        .order_by(col("roles.security_level").desc())
        .order_by(col("roles.weight").desc())
        .order_by("roles.id")
        .value("roles.name")
        .await
}

async fn can_post_comment(viewer: Option<&User>, article: &Article) -> laravel::Result<bool> {
    match viewer {
        Some(viewer) if article.can_comment => Ok(!article.has_reached_comment_limit(viewer).await?),
        _ => Ok(false),
    }
}

impl From<Article> for ArticleResource {
    fn from(article: Article) -> Self {
        Self {
            author: (*article.user).as_ref().map(PublicUser::from),
            image: (!article.image.is_empty()).then(|| url::to(&format!("/storage/{}", article.image))),
            created_at: article.created_at.map(iso_8601),
            id: article.id,
            slug: article.slug,
            title: article.title,
            short_story: article.short_story,
            full_story: article.full_story,
            can_comment: article.can_comment,
        }
    }
}

pub fn iso_8601(timestamp: Timestamp) -> String {
    timestamp.format("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

use laravel::auth::Auth;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use serde::Serialize;

use crate::actions;
use crate::http::handlers::articles::iso_8601;
use crate::models::{Article, ArticleComment, ArticleCommentPolicy, PublicUser, User};
use crate::rules::Wordfilter;
use crate::support::Data;
use crate::support::resource_collection::ResourceCollection;

#[laravel::input]
#[validate(authenticated)]
pub struct NewComment {
    #[validate(required, min_length(2), max_length(255), Wordfilter)]
    comment: String,
}

#[derive(Serialize)]
pub struct CommentResource {
    id: u64,
    comment: String,
    can_delete: bool,
    created_at: Option<String>,
    author: PublicUser,
}

pub async fn index(auth: Auth<User>, article: Article) -> laravel::Result<Json<ResourceCollection<CommentResource>>> {
    laravel::abort_if(article.is_trashed(), 404)?;

    let comments = article
        .comments()
        .with(ArticleComment::user)
        .order_by(ArticleComment::id)
        .paginate(20)
        .await?;

    let mut deletable = Vec::with_capacity(comments.items().len());
    for comment in comments.items() {
        deletable.push(auth.can(ArticleCommentPolicy::delete, comment).await?);
    }
    let mut deletable = deletable.into_iter();
    let comments = comments.map(|comment| CommentResource::new(comment, deletable.next().unwrap_or(false)));

    Ok(Json(ResourceCollection::new(comments)?))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    article: Article,
    Valid(input): Valid<NewComment>,
) -> laravel::Result<Created<Data<CommentResource>>> {
    laravel::abort_if(article.is_trashed(), 404)?;

    let mut comment = actions::articles::post_comment(&user, &article, &input.comment).await?;
    comment.load(ArticleComment::user).await?;
    let can_delete = user.can(ArticleCommentPolicy::delete, &comment).await?;

    Ok(Created(Data::new(CommentResource::new(comment, can_delete))))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, comment: ArticleComment) -> laravel::Result<NoContent> {
    user.authorize(ArticleCommentPolicy::delete, &comment).await?;

    comment.delete().await?;

    Ok(NoContent)
}

impl CommentResource {
    fn new(comment: ArticleComment, can_delete: bool) -> Self {
        Self {
            author: PublicUser::from(&*comment.user),
            created_at: comment.created_at.map(iso_8601),
            id: comment.id,
            comment: comment.comment,
            can_delete,
        }
    }
}

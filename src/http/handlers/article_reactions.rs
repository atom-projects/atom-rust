use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::{Deserialize, Serialize};

use crate::actions;
use crate::models::{Article, REACTIONS, User};
use crate::support::Data;

#[laravel::input]
pub struct ToggleReaction {
    #[validate(required)]
    reaction: String,
}

impl ValidatesRequest for ToggleReaction {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules.field("reaction", [Rule::one_of(REACTIONS)]))
    }
}

#[derive(Deserialize)]
pub struct ReactionParams {
    reaction: String,
}

#[derive(Serialize)]
pub struct ToggledReaction {
    success: bool,
    added: bool,
    username: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    article: Article,
    Valid(input): Valid<ToggleReaction>,
) -> laravel::Result<Json<Data<ToggledReaction>>> {
    laravel::abort_if(article.is_trashed(), 404)?;

    let added = actions::articles::toggle_reaction(&user, &article, &input.reaction).await?;

    Ok(Json(Data::new(ToggledReaction {
        success: true,
        added,
        username: user.username,
    })))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    article: Article,
    Params(params): Params<ReactionParams>,
) -> laravel::Result<NoContent> {
    laravel::abort_if(article.is_trashed(), 404)?;

    actions::articles::set_reaction(&user, &article, &params.reaction, true).await?;

    Ok(NoContent)
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    article: Article,
    Params(params): Params<ReactionParams>,
) -> laravel::Result<NoContent> {
    laravel::abort_if(article.is_trashed(), 404)?;

    actions::articles::set_reaction(&user, &article, &params.reaction, false).await?;

    Ok(NoContent)
}

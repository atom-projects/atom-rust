use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};

use crate::actions::installation;
use crate::models::User;
use crate::rules::{UsernameFormat, Wordfilter};

#[laravel::input]
pub struct ClaimOwner {
    #[validate(required, max_length(125), UsernameFormat, Wordfilter)]
    username: String,
    #[validate(required, email, max_length(255))]
    mail: String,
    #[validate(required, password(min = 12, mixed_case, numbers, symbols), confirmed)]
    password: Password,
}

impl ValidatesRequest for ClaimOwner {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let admin = installation::seeded_admin().await?.map(|admin| admin.id);

        Ok(rules
            .field("username", [Rule::unique(User::username).ignore(admin)])
            .field("mail", [Rule::unique(User::mail).ignore(admin)]))
    }
}

/// Turns the seeded `Admin` player into the owner's own account, so it keeps the top rank and the seeded content.
pub async fn update(Valid(form): Valid<ClaimOwner>) -> laravel::Result<NoContent> {
    let admin = installation::seeded_admin().await?.or_abort(409)?;

    installation::claim_owner(admin, &form.username, &form.mail, &form.password).await?;

    Ok(NoContent)
}

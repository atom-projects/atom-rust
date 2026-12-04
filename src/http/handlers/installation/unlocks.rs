use laravel::db::{self, values};
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::installation;
use crate::http::middleware::{code_matches, unlock};

#[laravel::input]
#[validate(anyone)]
pub struct Unlock {
    #[validate(required, max_length(255))]
    code: String,
}

pub async fn store(session: Session, request: Request) -> laravel::Result<NoContent> {
    laravel::abort_if(installation::is_complete().await?, 403)?;

    let ip = request.ip().to_string();
    laravel::abort_if(installation::claimed_by_another(&ip).await?, 403)?;
    let form: Unlock = request.validate().await?;
    if !code_matches(&form.code).await? {
        invalid!(code => "This setup code is not right. Run `install` again to get a new link.");
    }

    db::table("website_installation")
        .update(values! { user_ip: ip, updated_at: laravel::now().datetime() })
        .await?;
    session.regenerate()?;
    unlock(&session, &form.code);

    Ok(NoContent)
}

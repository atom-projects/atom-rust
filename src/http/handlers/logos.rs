use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::ValidatesRequest;
use serde::Serialize;

use crate::actions::logos;
use crate::models::User;
use crate::support::{Data, permissions};

#[laravel::input]
pub struct NewLogo {
    #[validate(required, image, mimes("png", "jpg", "jpeg", "gif", "webp"), max_kilobytes(1024))]
    logo: UploadedFile,
}

impl ValidatesRequest for NewLogo {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        match request.user::<User>().await? {
            Some(user) => permissions::allows(&user, "generate_logo").await,
            None => Ok(false),
        }
    }
}

#[derive(Serialize)]
pub struct GeneratedLogo {
    url: String,
}

pub async fn store(Valid(form): Valid<NewLogo>) -> laravel::Result<Json<Data<GeneratedLogo>>> {
    let public_path = logos::replace(&form.logo).await?;

    Ok(Json(Data::new(GeneratedLogo {
        url: url::to(&public_path),
    })))
}

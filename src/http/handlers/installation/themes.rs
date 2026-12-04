use laravel::prelude::*;

use crate::actions::installation::{self, ThemeBuild};
use crate::support::Data;

#[laravel::input]
#[validate(anyone)]
pub struct ChooseTheme {
    #[validate(required, one_of("atom", "dusk", "official"))]
    theme: String,
}

pub async fn show() -> laravel::Result<Json<Data<ThemeBuild>>> {
    Ok(Json(Data::new(installation::theme_build().await?)))
}

pub async fn update(Valid(form): Valid<ChooseTheme>) -> laravel::Result<Json<Data<ThemeBuild>>> {
    Ok(Json(Data::new(installation::save_theme(&form.theme).await?)))
}

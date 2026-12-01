use laravel::prelude::*;
use serde::Serialize;

use crate::models::HelpCenterCategory;
use crate::support::Data;

#[derive(Serialize)]
pub struct Category {
    id: u64,
    name: String,
    content: String,
    image_url: Option<String>,
    button_text: Option<String>,
    button_url: Option<String>,
    small_box: bool,
    button_color: String,
    button_border_color: String,
}

impl From<HelpCenterCategory> for Category {
    fn from(category: HelpCenterCategory) -> Self {
        Self {
            id: category.id,
            name: category.name,
            content: category.content,
            image_url: category.image_url,
            button_text: category.button_text,
            button_url: category.button_url,
            small_box: category.small_box,
            button_color: category.button_color,
            button_border_color: category.button_border_color,
        }
    }
}

pub async fn index() -> laravel::Result<Json<Data<Vec<Category>>>> {
    let categories = HelpCenterCategory::query()
        .order_by(HelpCenterCategory::position)
        .order_by(HelpCenterCategory::id)
        .get()
        .await?;

    Ok(Json(Data::new(categories.into_iter().map(Category::from).collect())))
}

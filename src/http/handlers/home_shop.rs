use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::homes::{ItemDefinition, storage_url};
use crate::models::{HomeCategory, HomeItem};
use crate::support::Data;

#[derive(Serialize)]
pub struct HomeShop {
    categories: Vec<Category>,
    items: Vec<ItemDefinition>,
}

#[derive(Serialize)]
pub struct Category {
    id: u64,
    name: String,
    icon: Option<String>,
}

pub async fn show() -> laravel::Result<Json<Data<HomeShop>>> {
    let categories = HomeCategory::query()
        .order_by(HomeCategory::order)
        .order_by(HomeCategory::id)
        .get()
        .await?;
    let items = HomeItem::query()
        .filter(HomeItem::is_enabled())
        .order_by(HomeItem::order)
        .order_by(HomeItem::id)
        .get()
        .await?;

    Ok(Json(Data::new(HomeShop {
        categories: categories
            .into_iter()
            .map(|category| Category {
                id: category.id,
                icon: category
                    .icon
                    .filter(|icon| !icon.trim().is_empty())
                    .map(|icon| storage_url(&icon)),
                name: category.name,
            })
            .collect(),
        items: items.iter().map(ItemDefinition::from).collect(),
    })))
}

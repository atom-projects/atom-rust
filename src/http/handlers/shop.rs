use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::url;
use serde::Serialize;

use crate::models::{ShopCategory, ShopPackage};
use crate::support::Data;
use crate::support::money::Currency;

#[laravel::query]
pub struct ShopFilters {
    category: Option<String>,
}

#[derive(Serialize)]
pub struct Catalog {
    categories: Vec<Category>,
    packages: Vec<Package>,
}

#[derive(Serialize)]
pub struct Category {
    id: u64,
    name: String,
    slug: String,
    icon: Option<String>,
}

#[derive(Serialize)]
pub struct Package {
    id: u64,
    name: String,
    description: Option<String>,
    image: Option<String>,
    price: Price,
    stock: Option<u32>,
    is_giftable: bool,
    available: bool,
    min_rank: Option<u32>,
    max_rank: Option<u32>,
    limit_per_user: Option<u32>,
    items: Vec<Item>,
}

#[derive(Serialize)]
pub struct Price {
    amount_minor: u32,
    currency: &'static str,
}

#[derive(Serialize)]
pub struct Item {
    id: u64,
    name: String,
    image: Option<String>,
    quantity: u32,
}

pub async fn index(Query(filters): Query<ShopFilters>) -> laravel::Result<Json<Data<Catalog>>> {
    let currency = Currency::storefront()?;
    let mut packages = ShopPackage::query();

    if let Some(slug) = filters.category {
        let category = ShopCategory::query()
            .filter(ShopCategory::slug.eq(slug))
            .first_or_fail()
            .await?;

        packages = packages.filter(ShopPackage::website_shop_category_id.eq(category.id));
    }

    let packages = packages
        .with(ShopPackage::items)
        .order_by(ShopPackage::sort_order)
        .order_by(ShopPackage::id)
        .get()
        .await?;
    let categories = ShopCategory::query()
        .filter(
            ShopCategory::is_active.eq(true)
                & db::exists(db::table("website_shop_packages").filter(
                    col("website_shop_packages.website_shop_category_id").eq(col("website_shop_categories.id")),
                )),
        )
        .order_by(ShopCategory::id)
        .get()
        .await?;

    Ok(Json(Data::new(Catalog {
        categories: categories
            .into_iter()
            .map(|category| Category {
                id: category.id,
                name: category.name,
                slug: category.slug,
                icon: category.icon,
            })
            .collect(),
        packages: packages
            .into_iter()
            .map(|package| Package {
                available: package.is_available(),
                items: package
                    .items
                    .iter()
                    .map(|item| Item {
                        id: item.id,
                        name: item.name.clone(),
                        image: item.image.as_deref().map(storage_url),
                        quantity: item.join.quantity,
                    })
                    .collect(),
                id: package.id,
                name: package.name,
                description: package.description,
                image: package.image.as_deref().map(storage_url),
                price: Price {
                    amount_minor: package.price,
                    currency: currency.code(),
                },
                stock: package.stock,
                is_giftable: package.is_giftable,
                min_rank: package.min_rank,
                max_rank: package.max_rank,
                limit_per_user: package.limit_per_user,
            })
            .collect(),
    })))
}

fn storage_url(path: &str) -> String {
    url::to(&format!("/storage/{path}"))
}

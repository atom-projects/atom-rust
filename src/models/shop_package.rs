use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, join_row, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[model(table = "website_shop_categories")]
pub struct ShopCategory {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub icon: Option<String>,
    #[default]
    pub sort_order: u32,
    #[default]
    pub is_active: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model(table = "website_shop_packages")]
pub struct ShopPackage {
    pub id: u64,
    pub website_shop_category_id: Option<u64>,
    #[default]
    pub sort_order: u32,
    pub name: String,
    pub description: Option<String>,
    pub image: Option<String>,
    pub price: u32,
    pub min_rank: Option<u32>,
    pub max_rank: Option<u32>,
    pub limit_per_user: Option<u32>,
    pub stock: Option<u32>,
    #[default]
    pub is_giftable: bool,
    pub available_from: Option<Timestamp>,
    pub available_to: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to_many(
        foreign_join_key = "website_shop_package_id",
        related_join_key = "website_shop_item_id"
    )]
    pub items: BelongsToMany<ShopItem, ShopPackageItem>,
}

impl ShopPackage {
    pub fn is_available(&self) -> bool {
        let now = laravel::now().timestamp();

        if self.available_from.is_some_and(|from| from > now) {
            return false;
        }
        if self.available_to.is_some_and(|to| to < now) {
            return false;
        }

        self.stock.is_none_or(|stock| stock > 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ShopItemType {
    Currency,
    Furniture,
    Badge,
    Rank,
}

#[model(table = "website_shop_items")]
pub struct ShopItem {
    pub id: u64,
    pub name: String,
    pub image: Option<String>,
    #[column("type")]
    pub kind: ShopItemType,
    pub type_value: String,
    #[default]
    pub is_active: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[join_row(table = "website_shop_package_items")]
pub struct ShopPackageItem {
    #[default]
    pub quantity: u32,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[factory(ShopCategory)]
pub struct ShopCategoryFactory;

impl ShopCategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ShopCategory> {
        let slug = fake.unique().user_name();

        create!(ShopCategory {
            name: &slug,
            slug: &slug,
            is_active: true,
        })
    }
}

#[factory(ShopPackage)]
pub struct ShopPackageFactory;

impl ShopPackageFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ShopPackage> {
        create!(ShopPackage {
            name: "Starter Bundle",
            price: 500_u32,
            is_giftable: true,
        })
    }
}

#[factory(ShopItem)]
pub struct ShopItemFactory;

impl ShopItemFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ShopItem> {
        create!(ShopItem {
            name: "100 Credits",
            kind: ShopItemType::Currency,
            type_value: "credits:100",
            is_active: true,
        })
    }
}

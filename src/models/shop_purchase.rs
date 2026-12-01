use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{ShopPackage, User};

#[model(table = "website_shop_purchases")]
pub struct ShopPurchase {
    pub id: u64,
    pub user_id: i32,
    pub website_shop_package_id: u64,
    pub gifted_to: Option<i32>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "website_shop_package_id")]
    pub package: BelongsTo<ShopPackage>,
    #[belongs_to(foreign_key = "gifted_to")]
    pub recipient: BelongsTo<Option<User>>,
}

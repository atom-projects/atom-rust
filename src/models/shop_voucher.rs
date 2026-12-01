use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

#[model(table = "website_shop_vouchers")]
pub struct ShopVoucher {
    pub id: u64,
    pub code: String,
    #[default]
    pub max_uses: u32,
    #[default]
    pub use_count: u32,
    pub amount: u64,
    pub expires_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl ShopVoucher {
    pub fn is_redeemable(&self) -> bool {
        let is_expired = self
            .expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp());
        let is_used_up = self.max_uses > 0 && self.use_count >= self.max_uses;

        !is_expired && !is_used_up
    }
}

#[model(table = "website_used_shop_vouchers")]
pub struct UsedShopVoucher {
    pub id: u64,
    pub user_id: i32,
    pub voucher_id: u64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[factory(ShopVoucher)]
pub struct ShopVoucherFactory;

impl ShopVoucherFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ShopVoucher> {
        create!(ShopVoucher {
            code: fake.unique().user_name(),
            amount: 100_u64,
        })
    }
}

use laravel::db;
use laravel::model::{FoundOrCreated, create, update};
use laravel::validation::invalid;

use crate::models::{ShopVoucher, UsedShopVoucher, User};

pub async fn redeem(user: &User, code: &str) -> laravel::Result<u64> {
    db::transaction(async |_| {
        let voucher = ShopVoucher::query()
            .filter(ShopVoucher::code.eq(code))
            .lock_for_update()
            .first()
            .await?;
        let Some(mut voucher) = voucher.filter(ShopVoucher::is_redeemable) else {
            invalid!(message => "No active voucher with the given code was found");
        };

        let used = UsedShopVoucher::first_or_create(
            UsedShopVoucher::user_id.eq(user.id) & UsedShopVoucher::voucher_id.eq(voucher.id),
            create!(UsedShopVoucher { .. }),
        )
        .found_or_created()
        .await?;
        if let FoundOrCreated::Found(_) = used {
            invalid!(message => "You can only use each shop voucher once");
        }

        User::query()
            .filter(User::id.eq(user.id))
            .increment(User::website_balance, voucher.amount)
            .await?;
        update!(voucher { use_count += 1 }).await?;

        if voucher.max_uses > 0 && voucher.use_count >= voucher.max_uses {
            update!(voucher {
                expires_at: laravel::now()
            })
            .await?;
        }

        Ok(voucher.amount)
    })
    .await
}

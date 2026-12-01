use laravel::db::{self, col, values};

use crate::models::{Settings, User};
use crate::support::currencies::{self, Currency};
use crate::support::php_values;

pub enum Claim {
    Claimed,
    NotEnoughReferrals,
    /// A player in the hotel keeps their balance in memory, so only RCON could grant it, and this app has no RCON.
    PlayerOnline,
}

pub async fn claim(user: &User, ip_address: &str) -> laravel::Result<Claim> {
    let settings = Settings::load().await?;
    let required = php_values::int(settings.get("referrals_needed"));
    let reward = php_values::int(settings.get("referral_reward_amount"));

    let (Ok(required), Ok(reward)) = (u64::try_from(required), i32::try_from(reward)) else {
        return Ok(Claim::NotEnoughReferrals);
    };
    if required < 1 || reward < 1 {
        return Ok(Claim::NotEnoughReferrals);
    }

    db::transaction_with_attempts(3, async |_| {
        let referrals: Option<(u64, u64)> = db::table("user_referrals")
            .select(["id", "referrals_total"])
            .filter(col("user_id").eq(user.id))
            .order_by("id")
            .lock_for_update()
            .first()
            .await?;

        let Some((id, total)) = referrals.filter(|(_, total)| *total >= required) else {
            return Ok(Claim::NotEnoughReferrals);
        };
        if user.online.unwrap_or_default() {
            return Ok(Claim::PlayerOnline);
        }

        db::table("user_referrals")
            .filter(col("id").eq(id))
            .update(values! { referrals_total: total - required })
            .await?;
        currencies::give(user, Currency::Diamonds, reward).await?;

        let now = laravel::now().timestamp();
        db::table("claimed_referral_logs")
            .insert(values! {
                user_id: user.id,
                ip_address: ip_address,
                created_at: now,
                updated_at: now,
            })
            .await?;

        Ok(Claim::Claimed)
    })
    .await
}

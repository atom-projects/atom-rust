use laravel::db::{self, col, values};
use laravel::model::update;
use sha2::{Digest, Sha256};

use crate::actions::shop::rejected;
use crate::models::{ShopItem, ShopItemType, ShopPackage, User};

const UNAVAILABLE: &str = "This package is currently unavailable";
const DUCKETS: i32 = 0;
const DIAMONDS: i32 = 5;
const GOTW_POINTS: i32 = 103;

// Writes go straight to the Plus tables, which the emulator overwrites for players who are online...
pub async fn deliver(user: &mut User, package: &ShopPackage) -> laravel::Result<()> {
    let items = package.items().joined().get().await?;

    if items.is_empty() {
        return Err(rejected(UNAVAILABLE));
    }

    for item in &items {
        let quantity = item.join.quantity;

        if !item.is_active || quantity < 1 {
            return Err(misconfigured(item));
        }

        match item.kind {
            ShopItemType::Currency => give_currency(user, item, quantity).await?,
            ShopItemType::Furniture => give_furniture(user, item, quantity).await?,
            ShopItemType::Badge => give_badges(user, item).await?,
            ShopItemType::Rank => give_rank(user, item).await?,
        }
    }

    Ok(())
}

async fn give_currency(user: &User, item: &ShopItem, quantity: u32) -> laravel::Result<()> {
    let Some((name, amount)) = item.type_value.split_once(':') else {
        return Err(misconfigured(item));
    };
    let amount = positive_integer(item, amount)?;
    let Some(total) = amount.checked_mul(i64::from(quantity)) else {
        return Err(misconfigured(item));
    };

    let user_id = user.id;
    let currency_type = match name.to_lowercase().as_str() {
        "credits" => {
            db::table("users")
                .filter(col("id").eq(user_id))
                .increment("credits", total)
                .await?;

            return Ok(());
        }
        "duckets" => DUCKETS,
        "diamonds" => DIAMONDS,
        "points" => GOTW_POINTS,
        _ => return Err(misconfigured(item)),
    };

    db::query!(
        "INSERT INTO user_currencies (user_id, type, amount) SELECT id, {currency_type}, {total} FROM users WHERE id = {user_id}
            ON DUPLICATE KEY UPDATE amount = user_currencies.amount + VALUES(amount)"
    )
    .statement()
    .await?;

    Ok(())
}

async fn give_furniture(user: &User, item: &ShopItem, quantity: u32) -> laravel::Result<()> {
    let base_item = positive_integer(item, &item.type_value)?;
    let rows: Vec<_> = (0..quantity)
        .map(|_| values! { user_id: user.id, room_id: 0, base_item: base_item, extra_data: "" })
        .collect();

    for chunk in rows.chunks(500) {
        db::table("items").insert(chunk.to_vec()).await?;
    }

    Ok(())
}

async fn give_badges(user: &User, item: &ShopItem) -> laravel::Result<()> {
    let codes: Vec<&str> = item
        .type_value
        .split(';')
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .collect();

    if codes.is_empty() {
        return Err(misconfigured(item));
    }

    for code in codes {
        grant_badge(user, code).await?;
    }

    Ok(())
}

// The lock row serializes grants of one badge code with the PHP app until the outer commit...
async fn grant_badge(user: &User, code: &str) -> laravel::Result<()> {
    let lock_key = hex::encode(Sha256::digest(code.to_lowercase().as_bytes()));
    let user_id = user.id;

    db::transaction(async |_| {
        db::table("website_badge_grant_locks")
            .insert_or_ignore(values! { lock_key: &lock_key })
            .await?;
        db::table("website_badge_grant_locks")
            .filter(col("lock_key").eq(&lock_key))
            .lock_for_update()
            .value::<String>("lock_key")
            .await?;

        db::table("user_badges")
            .insert_or_ignore(values! { user_id: user_id, badge_id: code, badge_slot: 0 })
            .await?;

        db::table("website_badge_grant_locks")
            .filter(col("lock_key").eq(&lock_key))
            .delete()
            .await?;

        Ok(())
    })
    .await
}

async fn give_rank(user: &mut User, item: &ShopItem) -> laravel::Result<()> {
    let Ok(rank) = u32::try_from(positive_integer(item, &item.type_value)?) else {
        return Err(misconfigured(item));
    };

    update!(user { rank: Some(rank) }).await?;

    Ok(())
}

fn positive_integer(item: &ShopItem, value: &str) -> laravel::Result<i64> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(misconfigured(item));
    }

    match value.trim_start_matches('0').parse::<i64>() {
        Ok(number) if number >= 1 => Ok(number),
        _ => Err(misconfigured(item)),
    }
}

fn misconfigured(item: &ShopItem) -> laravel::Error {
    laravel::report(laravel::Error::msg(format!(
        "Misconfigured shop item {}: {:?} => {}",
        item.id, item.kind, item.type_value
    )));

    rejected(UNAVAILABLE)
}

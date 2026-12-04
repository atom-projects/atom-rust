use laravel::db;
use laravel::model::update;
use serde::Serialize;

use crate::actions::shop::{fulfillment, rejected};
use crate::models::{ShopPackage, ShopPurchase, User};
use crate::services::rcon;
use crate::support::money::Currency;

const LOGOUT_FIRST: &str = "Please logout before purchasing a package";
const NOT_GIFTABLE: &str = "This package is not giftable";
const NO_LONGER_AVAILABLE: &str = "This package is no longer available";
const DISCONNECT_NOTICE: &str = "You are being disconnected so your package can be delivered safely. Please wait for the purchase to finish before reconnecting.";

#[derive(Serialize)]
pub struct Receipt {
    pub id: u64,
    pub package_name: String,
    pub recipient_username: String,
    pub charged: Charge,
}

#[derive(Serialize)]
pub struct Charge {
    pub amount_minor: u64,
    pub currency: &'static str,
}

pub async fn purchase(buyer: &User, package: &ShopPackage, receiver: Option<&str>) -> laravel::Result<Receipt> {
    let currency = Currency::storefront()?;
    let recipient = resolve_recipient(buyer, package, receiver).await?;

    ensure_eligible(&recipient, package, buyer).await?;
    ensure_within_limit(buyer, package).await?;
    ensure_affordable(buyer, package, currency)?;

    let recipient = disconnect(recipient).await?;

    fulfil(buyer, &recipient, package, currency).await
}

async fn resolve_recipient(buyer: &User, package: &ShopPackage, receiver: Option<&str>) -> laravel::Result<User> {
    let Some(receiver) = receiver.filter(|receiver| !receiver.trim().is_empty()) else {
        return Ok(buyer.clone());
    };

    if !package.is_giftable {
        return Err(rejected(NOT_GIFTABLE));
    }

    User::first_where(User::username.eq(receiver))
        .await?
        .ok_or_else(|| rejected("Recipient not found"))
}

async fn ensure_eligible(recipient: &User, package: &ShopPackage, buyer: &User) -> laravel::Result<()> {
    let is_gift = recipient.id != buyer.id;
    let rank = recipient.current_rank().await?;

    if is_gift && !package.is_giftable {
        return Err(rejected(NOT_GIFTABLE));
    }
    if !package.is_available() {
        return Err(rejected(NO_LONGER_AVAILABLE));
    }
    if package.min_rank.is_some_and(|min_rank| min_rank > 0 && rank < min_rank) {
        return Err(rejected(if is_gift {
            "The recipient's rank is too low to receive this package"
        } else {
            "Your rank is too low to purchase this package"
        }));
    }
    if package.max_rank.is_some_and(|max_rank| max_rank > 0 && rank > max_rank) {
        return Err(rejected(if is_gift {
            "The recipient's rank is too high to receive this package"
        } else {
            "Your rank is too high to purchase this package"
        }));
    }

    Ok(())
}

async fn ensure_within_limit(buyer: &User, package: &ShopPackage) -> laravel::Result<()> {
    let Some(limit) = package.limit_per_user.filter(|limit| *limit > 0) else {
        return Ok(());
    };

    let purchases = ShopPurchase::query()
        .filter(ShopPurchase::user_id.eq(buyer.id) & ShopPurchase::website_shop_package_id.eq(package.id))
        .count()
        .await?;

    if purchases >= u64::from(limit) {
        return Err(rejected(format!(
            "You have already purchased this package the maximum number of times ({limit})"
        )));
    }

    Ok(())
}

fn ensure_affordable(buyer: &User, package: &ShopPackage, currency: Currency) -> laravel::Result<()> {
    let price = u64::from(package.price);

    if buyer.website_balance < price {
        let missing = i64::try_from(price - buyer.website_balance).unwrap_or(i64::MAX);

        return Err(rejected(format!(
            "You need to top-up your account with another {} to purchase this package",
            currency.format(missing)
        )));
    }

    Ok(())
}

async fn disconnect(recipient: User) -> laravel::Result<User> {
    if !recipient.online.unwrap_or_default() {
        return Ok(recipient);
    }

    // The purchase runs inside a transaction, and the player must be gone before it checks again, so these go out now.
    let user_id = recipient.id.to_string();
    let alerted = send_now("alert_user", vec![user_id.clone(), DISCONNECT_NOTICE.to_owned()]).await;
    if !alerted || !send_now("disconnect_user", vec![user_id]).await {
        return Err(rejected(LOGOUT_FIRST));
    }

    let recipient = User::find_or_fail(recipient.id).await?;
    if recipient.online.unwrap_or_default() {
        return Err(rejected(LOGOUT_FIRST));
    }

    Ok(recipient)
}

async fn send_now(command: &str, parameters: Vec<String>) -> bool {
    rcon::send_command(command, parameters)
        .await
        .is_ok_and(|response| response.is_successful())
}

// Locking both users and the package serializes the balance, limit and stock checks...
async fn fulfil(buyer: &User, recipient: &User, package: &ShopPackage, currency: Currency) -> laravel::Result<Receipt> {
    db::transaction(async |_| {
        let mut users = User::query()
            .filter(User::id.is_in([buyer.id, recipient.id]))
            .order_by(User::id)
            .lock_for_update()
            .get()
            .await?;
        let locked_buyer = users.iter().find(|user| user.id == buyer.id).cloned();
        let locked_recipient = users.iter_mut().find(|user| user.id == recipient.id);
        let (Some(mut buyer), Some(recipient)) = (locked_buyer, locked_recipient) else {
            return Err(rejected("The buyer or recipient is no longer available"));
        };
        let Some(mut package) = ShopPackage::query()
            .filter(ShopPackage::id.eq(package.id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Err(rejected(NO_LONGER_AVAILABLE));
        };

        ensure_affordable(&buyer, &package, currency)?;
        if recipient.online.unwrap_or_default() {
            return Err(rejected(LOGOUT_FIRST));
        }
        ensure_eligible(recipient, &package, &buyer).await?;
        ensure_within_limit(&buyer, &package).await?;

        fulfillment::deliver(recipient, &package).await?;
        take_stock(&mut package).await?;

        let price = u64::from(package.price);
        update!(buyer { website_balance -= price }).await?;

        let gifted_to = (recipient.id != buyer.id).then_some(recipient.id);
        let purchase = ShopPurchase::create()
            .user_id(buyer.id)
            .website_shop_package_id(package.id)
            .gifted_to(gifted_to)
            .await?;

        Ok(Receipt {
            id: purchase.id,
            package_name: package.name.clone(),
            recipient_username: recipient.username.clone(),
            charged: Charge {
                amount_minor: price,
                currency: currency.code(),
            },
        })
    })
    .await
}

async fn take_stock(package: &mut ShopPackage) -> laravel::Result<()> {
    let Some(stock) = package.stock else {
        return Ok(());
    };

    if stock == 0 {
        return Err(rejected("This package is out of stock"));
    }

    update!(package { stock: Some(stock - 1) }).await?;

    Ok(())
}

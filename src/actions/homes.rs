use laravel::db::{self, col, values};
use laravel::errors::Status;
use laravel::model::{row, update};
use laravel::prelude::*;

use crate::models::{Currency, HomeItem, User, UserHomeItem};

const DUCKETS_TYPE: i32 = 0;
const DIAMONDS_TYPE: i32 = 5;
const GOTW_POINTS_TYPE: i32 = 103;

#[derive(Debug, thiserror::Error, Status)]
#[error("{0}")]
#[status(422)]
pub struct PurchaseRejected(String);

impl PurchaseRejected {
    fn error(message: impl Into<String>) -> laravel::Error {
        Self(message.into()).into()
    }
}

impl IntoResponse for &PurchaseRejected {
    fn into_response(self) -> Response {
        let body = serde_json::json!({ "code": "purchase_rejected", "message": self.0 });

        (StatusCode::UNPROCESSABLE_ENTITY, Json(body)).into_response()
    }
}

pub async fn buy(buyer_id: i32, item_id: u64, quantity: i32) -> laravel::Result<HomeItem> {
    db::transaction(async |_| {
        let buyer = User::query()
            .filter(User::id.eq(buyer_id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let mut item = HomeItem::query()
            .filter(HomeItem::id.eq(item_id))
            .lock_for_update()
            .first_or_fail()
            .await?;
        let currency = item
            .currency()
            .ok_or_else(|| laravel::Error::msg("The home item has an unknown currency type."))?;
        let total_price = i64::from(item.price) * i64::from(quantity);

        ensure_purchase_is_allowed(&buyer, &item, currency, quantity, total_price).await?;

        if !deduct(&buyer, currency, total_price).await? {
            return Err(PurchaseRejected::error("Insufficient balance."));
        }

        let rows = (0..quantity).map(|_| {
            row!(UserHomeItem {
                user_id: buyer.id,
                home_item_id: item.id,
                theme: item.default_theme(),
            })
        });
        UserHomeItem::insert(rows).await?;
        update!(item { total_bought += quantity }).await?;

        Ok(item)
    })
    .await
}

async fn ensure_purchase_is_allowed(
    buyer: &User,
    item: &HomeItem,
    currency: Currency,
    quantity: i32,
    total_price: i64,
) -> laravel::Result<()> {
    if buyer.online.unwrap_or_default() {
        return Err(PurchaseRejected::error("You must be offline to buy this item."));
    }

    if !item.enabled {
        return Err(PurchaseRejected::error("This item is not available for purchase."));
    }

    if item.has_exceeded_purchase_limit() {
        return Err(PurchaseRejected::error("This item exceeded the purchase limit."));
    }

    if let Some(limit) = item.limit
        && item.total_bought + quantity > limit
    {
        let max = limit - item.total_bought;

        return Err(PurchaseRejected::error(format!(
            "You can't buy more than {max} of this item."
        )));
    }

    if total_price > balance(buyer, currency).await? {
        return Err(PurchaseRejected::error(format!(
            "You don't have enough {} to buy this item.",
            currency.name()
        )));
    }

    if item.is_sold_once() && owns(buyer, item).await? {
        return Err(PurchaseRejected::error("You already have this item in your inventory."));
    }

    if item.is_sold_once() && quantity > 1 {
        return Err(PurchaseRejected::error("You can buy this item only once."));
    }

    Ok(())
}

async fn owns(buyer: &User, item: &HomeItem) -> laravel::Result<bool> {
    UserHomeItem::query()
        .filter(UserHomeItem::user_id.eq(buyer.id) & UserHomeItem::home_item_id.eq(item.id))
        .exists()
        .await
}

async fn balance(buyer: &User, currency: Currency) -> laravel::Result<i64> {
    let balance: Option<i32> = match activity_points_type(currency) {
        None => {
            db::table("users")
                .filter(col("id").eq(buyer.id))
                .value("credits")
                .await?
        }
        Some(kind) => {
            db::table("user_currencies")
                .filter(col("user_id").eq(buyer.id) & col("type").eq(kind))
                .value("amount")
                .await?
        }
    };

    Ok(balance.map(i64::from).unwrap_or_default())
}

async fn deduct(buyer: &User, currency: Currency, amount: i64) -> laravel::Result<bool> {
    if amount <= 0 {
        return Ok(true);
    }

    let updated = match activity_points_type(currency) {
        None => {
            db::table("users")
                .filter(col("id").eq(buyer.id) & col("credits").ge(amount))
                .update(values! { credits: col("credits") - amount })
                .await?
        }
        Some(kind) => {
            db::table("user_currencies")
                .filter(col("user_id").eq(buyer.id) & col("type").eq(kind) & col("amount").ge(amount))
                .update(values! { amount: col("amount") - amount })
                .await?
        }
    };

    Ok(updated == 1)
}

fn activity_points_type(currency: Currency) -> Option<i32> {
    match currency {
        Currency::Credits => None,
        Currency::Duckets => Some(DUCKETS_TYPE),
        Currency::Diamonds => Some(DIAMONDS_TYPE),
        Currency::Points => Some(GOTW_POINTS_TYPE),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum TagState {
    Text,
    Tag,
    Declaration,
    Comment,
    Processing,
}

// Ports PHP's strip_tags without allowed tags, so a `<` followed by whitespace stays text...
pub fn strip_tags(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut stripped = String::with_capacity(text.len());
    let mut state = TagState::Text;
    let mut depth = 0;
    let mut quote: Option<char> = None;

    for (index, &char) in chars.iter().enumerate() {
        let previous = |offset: usize| index.checked_sub(offset).map(|at| chars[at]);
        let is_before_space = chars.get(index + 1).is_some_and(|next| next.is_whitespace());

        if state != TagState::Text && state != TagState::Comment && matches!(char, '"' | '\'') {
            quote = match quote {
                None => Some(char),
                Some(open) if open == char => None,
                open => open,
            };
            continue;
        }

        state = match (state, char) {
            (TagState::Text, '<') if !is_before_space => TagState::Tag,
            (TagState::Text, _) => {
                stripped.push(char);
                TagState::Text
            }
            (TagState::Tag, '<') if quote.is_none() && !is_before_space => {
                depth += 1;
                TagState::Tag
            }
            (TagState::Tag | TagState::Declaration, '>') if depth > 0 => {
                depth -= 1;
                state
            }
            (TagState::Tag | TagState::Declaration | TagState::Processing, '>') if quote.is_none() => TagState::Text,
            (TagState::Tag, '!') if previous(1) == Some('<') => TagState::Declaration,
            (TagState::Tag, '?') if previous(1) == Some('<') => TagState::Processing,
            (TagState::Declaration, '-') if previous(1) == Some('-') && previous(2) == Some('!') => TagState::Comment,
            (TagState::Comment, '>') if previous(1) == Some('-') && previous(2) == Some('-') => TagState::Text,
            (state, _) => state,
        };

        if state == TagState::Text {
            quote = None;
        }
    }

    stripped
}

/// Gives a player the default background and the My Profile widget, unless they already own one.
pub async fn create_default_home(user_id: i32) -> laravel::Result<()> {
    let owned = db::table("user_home_items")
        .filter(col("user_id").eq(user_id))
        .select(["home_item_id"]);
    let owns = |kind: &str| db::table("home_items").filter(col("id").is_in(owned.clone()) & col("type").eq(kind));
    let has_background = owns("b").exists().await?;
    let has_profile_widget = owns("w").filter(col("name").eq("My Profile")).exists().await?;

    let background: Option<u64> = match has_background {
        true => None,
        false => {
            db::table("home_items")
                .filter(col("type").eq("b"))
                .order_by("id")
                .value("id")
                .await?
        }
    };
    let widget: Option<u64> = match has_profile_widget {
        true => None,
        false => {
            db::table("home_items")
                .filter(col("type").eq("w") & col("name").eq("My Profile"))
                .order_by("id")
                .value("id")
                .await?
        }
    };
    let now = laravel::now().timestamp();

    if let Some(background) = background {
        db::table("user_home_items")
            .insert(values! {
                user_id: user_id, home_item_id: background, x: 0, y: 0, z: 0, placed: true,
                theme: None::<String>, created_at: now, updated_at: now,
            })
            .await?;
    }

    if let Some(widget) = widget {
        db::table("user_home_items")
            .insert(values! {
                user_id: user_id, home_item_id: widget, x: 300, y: 100, z: 1, placed: true,
                theme: "default", created_at: now, updated_at: now,
            })
            .await?;
    }

    Ok(())
}

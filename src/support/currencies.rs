use laravel::db::{self, col};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Credits,
    Duckets,
    Diamonds,
    Points,
}

impl Currency {
    /// The `user_currencies` type Plus stores an activity point in. Credits live on `users`.
    const fn plus_type(self) -> Option<i32> {
        match self {
            Self::Credits => None,
            Self::Duckets => Some(0),
            Self::Diamonds => Some(5),
            Self::Points => Some(103),
        }
    }
}

pub async fn balance(user_id: i32, currency: Currency) -> laravel::Result<i64> {
    let amount: Option<Option<i32>> = match currency.plus_type() {
        None => {
            db::table("users")
                .filter(col("id").eq(user_id))
                .value("credits")
                .await?
        }
        Some(kind) => {
            db::table("user_currencies")
                .filter(col("user_id").eq(user_id) & col("type").eq(kind))
                .value("amount")
                .await?
        }
    };

    Ok(amount.flatten().map_or(0, i64::from))
}

/// The player's duckets, diamonds and points, read in one query.
pub async fn activity_points(user_id: i32) -> laravel::Result<ActivityPoints> {
    let kinds = [Currency::Duckets, Currency::Diamonds, Currency::Points].map(Currency::plus_type);
    let rows: Vec<(i32, Option<i32>)> = db::table("user_currencies")
        .select(["type", "amount"])
        .filter(col("user_id").eq(user_id) & col("type").is_in(kinds.into_iter().flatten().collect::<Vec<_>>()))
        .get()
        .await?;
    let amount = |currency: Currency| {
        rows.iter()
            .find(|(kind, _)| Some(*kind) == currency.plus_type())
            .and_then(|(_, amount)| *amount)
            .map_or(0, i64::from)
    };

    Ok(ActivityPoints {
        duckets: amount(Currency::Duckets),
        diamonds: amount(Currency::Diamonds),
        points: amount(Currency::Points),
    })
}

pub struct ActivityPoints {
    pub duckets: i64,
    pub diamonds: i64,
    pub points: i64,
}

pub async fn give(user: &User, currency: Currency, amount: i32) -> laravel::Result<()> {
    if amount == 0 {
        return Ok(());
    }

    let Some(kind) = currency.plus_type() else {
        db::table("users")
            .filter(col("id").eq(user.id))
            .increment("credits", amount)
            .await?;

        return Ok(());
    };
    let user_id = user.id;

    db::query!(
        "INSERT INTO user_currencies (user_id, type, amount) SELECT id, {kind}, {amount} FROM users WHERE id = {user_id}
            ON DUPLICATE KEY UPDATE amount = user_currencies.amount + VALUES(amount)"
    )
    .insert()
    .await?;

    Ok(())
}

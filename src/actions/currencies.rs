use laravel::errors::Status;

use crate::models::User;
use crate::services::rcon;
use crate::support::currencies::{self, Currency};

#[derive(Debug, thiserror::Error, Status)]
#[status(503)]
#[error("Cannot grant {currency:?} to online player {user_id} without a connected RCON.")]
pub struct CurrencyGrantRefused {
    user_id: i32,
    currency: Currency,
}

/// Adjusts a balance live through the emulator when it is connected, or in the database, as PHP
/// `SendCurrency` does. A player in the hotel writes their balance back on disconnect, so a
/// database grant under an online player would be lost.
pub async fn send(user: &User, currency: Currency, amount: i32) -> laravel::Result<()> {
    if amount == 0 {
        return Ok(());
    }

    if rcon::is_connected().await {
        return rcon::give_currency(user.id, live(currency), i64::from(amount)).await;
    }

    if user.online.unwrap_or_default() {
        return Err(CurrencyGrantRefused {
            user_id: user.id,
            currency,
        }
        .into());
    }

    currencies::give(user, currency, amount).await
}

fn live(currency: Currency) -> rcon::Currency {
    match currency {
        Currency::Credits => rcon::Currency::Credits,
        Currency::Duckets => rcon::Currency::Duckets,
        Currency::Diamonds => rcon::Currency::Diamonds,
        Currency::Points => rcon::Currency::Points,
    }
}

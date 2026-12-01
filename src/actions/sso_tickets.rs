use std::net::IpAddr;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::db::{self, col, values};
use laravel::prelude::*;

use crate::models::User;

const ATTEMPTS: usize = 5;
const LIFETIME_SECONDS: i64 = 300;

/// Records the player's address and gives them a fresh ticket that the Plus emulator accepts once, within five minutes.
pub async fn issue(user: &User, ip: IpAddr) -> laravel::Result<String> {
    db::table("users")
        .filter(col("id").eq(user.id))
        .update(values! { ip_last: ip.to_string() })
        .await?;

    for _ in 0..ATTEMPTS {
        let ticket = random_ticket()?;
        let expires_at = laravel::now()
            .plus(LIFETIME_SECONDS.seconds())
            .format("%Y-%m-%d %H:%M:%S%.6f")
            .to_string();

        let updated = db::table("users")
            .filter(col("id").eq(user.id))
            .update(values! {
                auth_ticket: &ticket,
                auth_ticket_expires_at: expires_at,
                auth_ticket_exchanged: false,
                auth_ticket_session: None::<String>,
            })
            .await?;

        if updated == 1 {
            return Ok(ticket);
        }
    }

    Err(laravel::Error::msg("Failed to issue a PlusEMU SSO ticket."))
}

fn random_ticket() -> laravel::Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;

    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

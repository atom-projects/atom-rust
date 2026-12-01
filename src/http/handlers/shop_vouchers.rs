use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::{Rules, ValidatesRequest};
use serde::Serialize;

use crate::actions::shop::vouchers;
use crate::models::User;
use crate::rules::with_captcha;
use crate::support::Data;
use crate::support::money::Currency;

#[laravel::input]
pub struct RedeemVoucher {
    #[validate(required, max_length(64))]
    code: String,
    #[serde(rename = "g-recaptcha-response")]
    recaptcha: Option<String>,
    #[serde(rename = "cf-turnstile-response")]
    turnstile: Option<String>,
}

impl ValidatesRequest for RedeemVoucher {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(with_captcha(rules, request.ip()))
    }
}

#[derive(Serialize)]
pub struct Redemption {
    credited: Credit,
}

#[derive(Serialize)]
pub struct Credit {
    amount_minor: u64,
    currency: &'static str,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(voucher): Valid<RedeemVoucher>,
) -> laravel::Result<Json<Data<Redemption>>> {
    let currency = Currency::storefront()?;
    let amount = vouchers::redeem(&user, &voucher.code).await?;

    Ok(Json(Data::new(Redemption {
        credited: Credit {
            amount_minor: amount,
            currency: currency.code(),
        },
    })))
}

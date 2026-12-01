use laravel::http::Created;
use laravel::prelude::*;

use super::ItemDefinition;
use crate::actions::homes::{self, PurchaseRejected};
use crate::models::{HomeItem, HomePolicy, User};
use crate::support::Data;

#[laravel::input]
#[validate(authorize(HomePolicy::update, route("user")))]
pub struct BuyItem {
    #[validate(required, exists(HomeItem::id, filter = HomeItem::is_enabled()))]
    item_id: u64,
    #[validate(required, between(1, 100))]
    quantity: i32,
}

pub async fn store(
    Authenticated(buyer): Authenticated<User>,
    Valid(purchase): Valid<BuyItem>,
) -> laravel::Result<Response> {
    match homes::buy(buyer.id, purchase.item_id, purchase.quantity).await {
        Ok(item) => Ok(Created(Data::new(ItemDefinition::from(&item))).into_response()),
        Err(error) => match error.downcast_ref::<PurchaseRejected>() {
            Some(rejected) => Ok(rejected.into_response()),
            None => Err(error),
        },
    }
}

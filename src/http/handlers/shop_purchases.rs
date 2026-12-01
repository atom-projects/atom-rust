use laravel::auth::Authenticated;
use laravel::http::Created;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::shop::idempotency::{self, Operation};
use crate::actions::shop::purchases;
use crate::models::{ShopPackage, ShopPurchase, User};
use crate::support::Data;
use crate::support::dates::iso8601;

const PER_PAGE: u64 = 20;

#[laravel::input]
#[validate(authenticated)]
pub struct PurchasePackage {
    #[validate(max_length(25))]
    receiver: Option<String>,
}

#[derive(Serialize)]
struct PurchaseRequest<'a> {
    package_id: u64,
    receiver: Option<&'a str>,
}

#[derive(Serialize)]
pub struct Purchase {
    id: u64,
    package_id: u64,
    package_name: Option<String>,
    recipient_username: Option<String>,
    created_at: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let purchases = ShopPurchase::query()
        .filter(ShopPurchase::user_id.eq(user.id))
        .with((ShopPurchase::package, ShopPurchase::recipient))
        .order_by(ShopPurchase::id.desc())
        .paginate(PER_PAGE)
        .await?
        .map(|purchase| Purchase {
            id: purchase.id,
            package_id: purchase.website_shop_package_id,
            package_name: Some(purchase.package.name.clone()),
            recipient_username: purchase.recipient.as_ref().map(|recipient| recipient.username.clone()),
            created_at: purchase.created_at.map(iso8601),
        });

    Ok(Json(resource_page(serde_json::to_value(purchases)?)))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    package: ShopPackage,
    input: ValidRequest<PurchasePackage>,
) -> laravel::Result<Created<Data<Value>>> {
    let key = input.request().header("idempotency-key");
    let receiver = input.receiver.as_deref();
    let request = PurchaseRequest {
        package_id: package.id,
        receiver,
    };

    let receipt = idempotency::run(&user, Operation::PackagePurchase, key, &request, async |_| {
        Ok(serde_json::to_value(
            purchases::purchase(&user, &package, receiver).await?,
        )?)
    })
    .await?;

    Ok(Created(Data::new(receipt)))
}

// Shapes a paginator like a PHP resource collection, which the themes read from `meta`...
fn resource_page(mut page: Value) -> Value {
    let mut take = |key: &str| page[key].take();

    json!({
        "data": take("data"),
        "links": {
            "first": take("first_page_url"),
            "last": take("last_page_url"),
            "prev": take("prev_page_url"),
            "next": take("next_page_url"),
        },
        "meta": {
            "current_page": take("current_page"),
            "from": take("from"),
            "last_page": take("last_page"),
            "links": take("links"),
            "path": take("path"),
            "per_page": take("per_page"),
            "to": take("to"),
            "total": take("total"),
        },
    })
}

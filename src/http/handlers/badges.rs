use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::{Field, RuleError, ValidationRule};
use serde::Serialize;
use serde_json::json;

use crate::actions::drawn_badges::{self, BadgeImageProblem, BadgePurchaseError};
use crate::models::{Settings, User};
use crate::support::{Data, php};

#[derive(Serialize)]
pub struct BadgePrice {
    cost: i64,
    currency: String,
}

#[derive(Serialize)]
pub struct PurchasedBadge {
    badge_url: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewDrawnBadge {
    #[validate(required, BadgeImage)]
    badge_data: String,
    #[validate(required, max_length(255))]
    badge_name: String,
    #[validate(required, max_length(255))]
    badge_description: String,
}

pub async fn index() -> laravel::Result<Json<Data<BadgePrice>>> {
    let settings = Settings::load().await?;

    Ok(Json(Data::new(BadgePrice {
        cost: settings.get("drawbadge_currency_value").map_or(150, php::int),
        currency: settings.get("drawbadge_currency_type").unwrap_or("credits").to_owned(),
    })))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(badge): Valid<NewDrawnBadge>,
) -> laravel::Result<Response> {
    let purchase = drawn_badges::create(&user, &badge.badge_data, &badge.badge_name, &badge.badge_description).await;

    match purchase {
        Ok(badge) => Ok((
            StatusCode::CREATED,
            Json(Data::new(PurchasedBadge {
                badge_url: url::to(&badge.badge_url),
            })),
        )
            .into_response()),
        Err(error) => match error.downcast_ref::<BadgePurchaseError>() {
            Some(failure) => Ok(rejected(&error, failure)),
            None => Err(error),
        },
    }
}

fn rejected(error: &laravel::Error, failure: &BadgePurchaseError) -> Response {
    let status = error.status();
    let message = if status.is_server_error() {
        laravel::report(error.clone());

        "The request could not be completed.".to_owned()
    } else {
        failure.to_string()
    };

    (
        status,
        Json(json!({ "code": "badge_purchase_failed", "message": message })),
    )
        .into_response()
}

pub struct BadgeImage;

impl ValidationRule for BadgeImage {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let value = field.value.and_then(|value| value.as_str()).unwrap_or_default();

        match drawn_badges::inspect(value) {
            Ok(()) => Ok(()),
            Err(BadgeImageProblem::NotBase64) => Err(field.reject("The badge image is not valid base64 data.")),
            Err(BadgeImageProblem::TooLarge) => Err(field.reject("The badge image is too large.")),
            Err(BadgeImageProblem::NotABadgeGif) => Err(field.reject("The badge must be a 40x40 GIF image.")),
        }
    }
}

use laravel::db::{self, col, values};
use laravel::http::NoContent;
use laravel::prelude::*;

use crate::models::Settings;

/// The settings the installer shows. The other settings keep their defaults and stay editable in housekeeping.
pub const KEYS: [&str; 14] = [
    "hotel_name",
    "cms_color_mode",
    "start_credits",
    "start_duckets",
    "start_diamonds",
    "start_points",
    "disable_registration",
    "requires_beta_code",
    "max_accounts_per_ip",
    "give_hc_on_register",
    "website_wordfilter_enabled",
    "max_comment_per_article",
    "google_recaptcha_enabled",
    "cloudflare_turnstile_enabled",
];

/// The same rules as PHP `InstallationSetup`.
#[laravel::input]
#[validate(anyone)]
pub struct HotelSettings {
    #[validate(filled, max_length(100))]
    hotel_name: Option<String>,
    #[validate(one_of("light", "dark"))]
    cms_color_mode: Option<String>,
    #[validate(min_value(0), max_value(2147483647))]
    start_credits: Option<i64>,
    #[validate(min_value(0), max_value(2147483647))]
    start_duckets: Option<i64>,
    #[validate(min_value(0), max_value(2147483647))]
    start_diamonds: Option<i64>,
    #[validate(min_value(0), max_value(2147483647))]
    start_points: Option<i64>,
    #[validate(min_value(0), max_value(2147483647))]
    max_accounts_per_ip: Option<i64>,
    #[validate(min_value(0), max_value(2147483647))]
    max_comment_per_article: Option<i64>,
    #[validate(one_of("0", "1"))]
    disable_registration: Option<String>,
    #[validate(one_of("0", "1"))]
    requires_beta_code: Option<String>,
    #[validate(one_of("0", "1"))]
    give_hc_on_register: Option<String>,
    #[validate(one_of("0", "1"))]
    website_wordfilter_enabled: Option<String>,
    #[validate(one_of("0", "1"))]
    google_recaptcha_enabled: Option<String>,
    #[validate(one_of("0", "1"))]
    cloudflare_turnstile_enabled: Option<String>,
}

pub async fn update(Valid(form): Valid<HotelSettings>) -> laravel::Result<NoContent> {
    let numbers = [
        ("start_credits", form.start_credits),
        ("start_duckets", form.start_duckets),
        ("start_diamonds", form.start_diamonds),
        ("start_points", form.start_points),
        ("max_accounts_per_ip", form.max_accounts_per_ip),
        ("max_comment_per_article", form.max_comment_per_article),
    ]
    .map(|(key, value)| (key, value.map(|value| value.to_string())));
    let texts = [
        ("hotel_name", form.hotel_name),
        ("cms_color_mode", form.cms_color_mode),
        ("disable_registration", form.disable_registration),
        ("requires_beta_code", form.requires_beta_code),
        ("give_hc_on_register", form.give_hc_on_register),
        ("website_wordfilter_enabled", form.website_wordfilter_enabled),
        ("google_recaptcha_enabled", form.google_recaptcha_enabled),
        ("cloudflare_turnstile_enabled", form.cloudflare_turnstile_enabled),
    ];

    db::transaction(async |_| {
        for (key, value) in numbers.into_iter().chain(texts) {
            if let Some(value) = value {
                db::table("website_settings")
                    .filter(col("key").eq(key))
                    .update(values! { value: value })
                    .await?;
            }
        }

        Ok(())
    })
    .await?;
    Settings::forget().await?;

    Ok(NoContent)
}

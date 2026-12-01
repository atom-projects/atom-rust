use laravel::auth::Auth;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{Settings, User, WebsiteLanguage};
use crate::support::Data;

#[derive(Serialize)]
pub struct Bootstrap {
    hotel_name: String,
    hotel_description: String,
    discord_url: Option<String>,
    viewer: Option<Viewer>,
    mode: &'static str,
    emulator: &'static str,
    maintenance: bool,
    online_count: u64,
    locales: Vec<Locale>,
    color_mode: &'static str,
    registration: Registration,
}

#[derive(Serialize)]
pub struct Viewer {
    id: i32,
    username: String,
}

#[derive(Serialize)]
pub struct Locale {
    name: String,
    locale: String,
}

#[derive(Serialize)]
pub struct Registration {
    enabled: bool,
    requires_beta_code: bool,
}

pub async fn show(auth: Auth<User>) -> laravel::Result<Json<Data<Bootstrap>>> {
    let settings = Settings::load().await?;
    let viewer = auth.user().await?.map(|user| Viewer {
        id: user.id,
        username: user.username,
    });
    let online_count = User::query().filter(User::online.eq(true)).count().await?;
    let locales = WebsiteLanguage::all()
        .await?
        .into_iter()
        .map(|language| Locale {
            name: language.language,
            locale: language.country_code,
        })
        .collect();

    Ok(Json(Data::new(Bootstrap {
        hotel_name: settings.get("hotel_name").unwrap_or("Atom").to_owned(),
        hotel_description: settings.get("hotel_description").unwrap_or_default().to_owned(),
        discord_url: settings.get("discord_invitation_link").map(str::to_owned),
        viewer,
        mode: "headless",
        emulator: "plus",
        maintenance: settings.is_enabled("maintenance_enabled"),
        online_count,
        locales,
        color_mode: if settings.get("cms_color_mode") == Some("dark") {
            "dark"
        } else {
            "light"
        },
        registration: Registration {
            enabled: !settings.is_enabled("disable_registration"),
            requires_beta_code: settings.is_enabled("requires_beta_code"),
        },
    })))
}

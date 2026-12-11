use laravel::auth::Auth;
use laravel::config::Section;
use laravel::prelude::*;
use laravel::url;
use serde::Serialize;

use crate::actions::installation;
use crate::config::hotel::{Captcha as CaptchaKeys, Clients as ClientSwitches, Localization, Reactions};
use crate::config::paypal::Paypal;
use crate::models::{Settings, User, WebsiteLanguage};
use crate::rules::{recaptcha_enabled, turnstile_enabled};
use crate::support::{Data, locale, permissions};

const FEATURES: [&str; 1] = ["rare-values"];

const OPERATIONS: [&str; 16] = [
    "articles",
    "accounts",
    "directory",
    "staff",
    "teams",
    "leaderboards",
    "applications",
    "shop",
    "paypal",
    "vouchers",
    "referrals",
    "support",
    "homes",
    "badges",
    "logo",
    "nitro",
];

#[derive(Serialize)]
pub struct Bootstrap {
    discord_url: Option<String>,
    discord_widget_id: Option<String>,
    tinymce_api_key: Option<String>,
    viewer: Option<Viewer>,
    housekeeping_url: String,
    captcha: Captcha,
    hotel_name: String,
    hotel_description: String,
    mode: &'static str,
    installed: bool,
    maintenance: bool,
    online_count: u64,
    latest_photos: [(); 0],
    emulator: &'static str,
    features: [&'static str; 1],
    locale: String,
    locales: Vec<Locale>,
    assets: Assets,
    color_mode: &'static str,
    clients: Clients,
    payments: Payments,
    registration: Registration,
    reactions: Vec<String>,
    operations: [&'static str; 16],
    currency: String,
}

#[derive(Serialize)]
pub struct Viewer {
    id: i32,
    username: String,
    two_factor_enabled: bool,
    requires_two_factor: bool,
    can_access_housekeeping: bool,
    can_show_housekeeping_link: bool,
    can_generate_logo: bool,
}

#[derive(Serialize)]
pub struct Captcha {
    recaptcha_enabled: bool,
    recaptcha_site_key: Option<String>,
    turnstile_enabled: bool,
    turnstile_site_key: Option<String>,
}

#[derive(Serialize)]
pub struct Locale {
    name: String,
    locale: String,
}

#[derive(Serialize)]
pub struct Assets {
    header: String,
    me_backdrop: String,
    logo: String,
    avatar: Option<String>,
    badge: String,
}

#[derive(Serialize)]
pub struct Clients {
    flash_enabled: bool,
    air_enabled: bool,
    buttons_enabled: bool,
}

#[derive(Serialize)]
pub struct Payments {
    paypal_configured: bool,
}

#[derive(Serialize)]
pub struct Registration {
    enabled: bool,
    requires_beta_code: bool,
}

pub async fn show(
    auth: Auth<User>,
    captcha: Section<CaptchaKeys>,
    clients: Section<ClientSwitches>,
    paypal: Section<Paypal>,
    reactions: Section<Reactions>,
    localization: Section<Localization>,
    request: Request,
) -> laravel::Result<Json<Data<Bootstrap>>> {
    let settings = Settings::load().await?;
    let installed = installation::is_complete().await?;
    let viewer = match auth.user().await? {
        Some(user) => Some(viewer(user, &settings).await?),
        None => None,
    };

    Ok(Json(Data::new(Bootstrap {
        discord_url: owned(settings.get("discord_invitation_link")),
        discord_widget_id: owned(settings.get("discord_widget_id")),
        tinymce_api_key: owned(settings.get("tinymce_api_key")),
        viewer,
        housekeeping_url: url::to("/housekeeping"),
        captcha: Captcha {
            recaptcha_enabled: recaptcha_enabled(&settings),
            recaptcha_site_key: captcha.recaptcha_site_key.clone(),
            turnstile_enabled: turnstile_enabled(&settings),
            turnstile_site_key: captcha.turnstile_site_key.clone(),
        },
        hotel_name: settings
            .get("hotel_name")
            .unwrap_or(&laravel::config().app.name)
            .to_owned(),
        hotel_description: settings.get("hotel_description").unwrap_or_default().to_owned(),
        mode: "headless",
        installed,
        maintenance: settings.is_enabled("maintenance_enabled"),
        online_count: if installed { online_count().await? } else { 0 },
        latest_photos: [],
        emulator: "plus",
        features: FEATURES,
        locale: locale::preferred(request.header("accept-language"), &localization),
        locales: if installed { locales().await? } else { Vec::new() },
        assets: assets(&settings),
        color_mode: if settings.get("cms_color_mode") == Some("dark") {
            "dark"
        } else {
            "light"
        },
        clients: Clients {
            flash_enabled: clients.flash_enabled,
            air_enabled: clients.air_enabled,
            buttons_enabled: settings.is_enabled("enable_client_buttons"),
        },
        payments: Payments {
            paypal_configured: paypal.is_configured(),
        },
        registration: Registration {
            enabled: !settings.is_truthy("disable_registration"),
            requires_beta_code: settings.is_truthy("requires_beta_code"),
        },
        reactions: reactions.names.clone(),
        operations: OPERATIONS,
        currency: paypal.currency_code(),
    })))
}

async fn viewer(user: User, settings: &Settings) -> laravel::Result<Viewer> {
    Ok(Viewer {
        two_factor_enabled: user.has_two_factor(),
        requires_two_factor: settings.requires_two_factor(&user).await?,
        can_access_housekeeping: permissions::allows_in_housekeeping(&user, "can_access_housekeeping").await?,
        can_show_housekeeping_link: permissions::allows(&user, "housekeeping_access").await?,
        can_generate_logo: permissions::allows(&user, "generate_logo").await?,
        id: user.id,
        username: user.username,
    })
}

async fn online_count() -> laravel::Result<u64> {
    User::query().filter(User::online.eq(true)).count().await
}

async fn locales() -> laravel::Result<Vec<Locale>> {
    Ok(WebsiteLanguage::all()
        .await?
        .into_iter()
        .map(|language| Locale {
            name: language.language,
            locale: language.country_code,
        })
        .collect())
}

fn assets(settings: &Settings) -> Assets {
    let asset = |key: &str, default: &str| url::to(settings.get(key).unwrap_or(default));

    Assets {
        header: asset("cms_header", "/assets/images/kasja_mepage_header.png"),
        me_backdrop: asset("cms_me_backdrop", "/assets/images/kasja_mepage_image.png"),
        logo: asset("cms_logo", "/assets/images/logo.png"),
        avatar: owned(settings.get("avatar_imager")),
        badge: asset("badges_path", "/client/flash/c_images/album1584"),
    }
}

fn owned(value: Option<&str>) -> Option<String> {
    value.map(str::to_owned)
}

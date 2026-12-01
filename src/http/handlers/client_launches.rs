use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::http::header;
use laravel::prelude::*;
use laravel::url;
use laravel::validation::ValidRequest;
use serde::Serialize;

use crate::actions::sso_tickets;
use crate::config::client::{ClientConfig, FlashConfig};
use crate::models::{Settings, User};
use crate::support::{Data, php};

#[laravel::input]
#[validate(authenticated)]
pub struct Launch {
    #[validate(one_of("nitro", "flash", "air"))]
    client: Option<String>,
}

#[derive(Default, Serialize)]
pub struct ClientLaunch {
    client: String,
    sso: String,
    url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(flatten)]
    external: Option<FlashFiles>,
}

#[derive(Serialize)]
pub struct FlashFiles {
    external_productdata: String,
    external_furnidata: String,
    external_texts: String,
    external_variables: String,
    external_figuredata: String,
    external_figuremap: String,
    external_override_texts: String,
    external_override_variables: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    client: Section<ClientConfig>,
    flash: Section<FlashConfig>,
    launch: ValidRequest<Launch>,
) -> laravel::Result<Response> {
    let kind = launch.client.clone().unwrap_or_else(|| "nitro".to_owned());
    laravel::abort_if(kind == "flash" && !client.flash_enabled, 404)?;
    laravel::abort_if(kind == "air" && !client.air_enabled, 404)?;

    let sso = sso_tickets::issue(&user, launch.request().ip()).await?;
    let data = match kind.as_str() {
        "air" => ClientLaunch {
            url: format!(
                "habbo://hab?server={}&token={}",
                php::raw_url_encode(&host_of(&laravel::config().app.url)),
                php::raw_url_encode(&sso)
            ),
            ..ClientLaunch::default()
        },
        "nitro" => {
            let settings = Settings::load().await?;
            let nitro_path = settings.get("nitro_path").unwrap_or(&client.nitro_path);

            ClientLaunch {
                url: format!(
                    "{}/index.html?sso={}",
                    url::to(nitro_path).trim_end_matches('/'),
                    php::raw_url_encode(&sso)
                ),
                ..ClientLaunch::default()
            }
        }
        _ => flash_launch(&flash),
    };

    Ok((
        [(header::CACHE_CONTROL, "no-store, private")],
        Json(Data::new(ClientLaunch {
            client: kind,
            sso,
            ..data
        })),
    )
        .into_response())
}

fn flash_launch(flash: &FlashConfig) -> ClientLaunch {
    let base = url::to(flash.swf_base_path.as_deref().unwrap_or_default())
        .trim_end_matches('/')
        .to_owned();
    let file = |name: &Option<String>| format!("{base}/{}", name.as_deref().unwrap_or_default());

    ClientLaunch {
        url: format!(
            "{base}/{}/{}",
            flash.production_folder.as_deref().unwrap_or_default(),
            flash.habbo_swf
        ),
        host: Some(flash.host.clone()),
        port: Some(flash.port),
        external: Some(FlashFiles {
            external_productdata: file(&flash.external_productdata),
            external_furnidata: file(&flash.external_furnidata),
            external_texts: file(&flash.external_texts),
            external_variables: file(&flash.external_variables),
            external_figuredata: file(&flash.external_figuredata),
            external_figuremap: file(&flash.external_figuremap),
            external_override_texts: file(&flash.external_override_texts),
            external_override_variables: file(&flash.external_override_variables),
        }),
        ..ClientLaunch::default()
    }
}

/// The host part of a URL, as PHP's `parse_url($url, PHP_URL_HOST)` returns it.
fn host_of(app_url: &str) -> String {
    let authority = app_url
        .split_once("://")
        .map_or(app_url, |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let authority = authority.rsplit_once('@').map_or(authority, |(_, host)| host);

    match authority.strip_prefix('[') {
        Some(rest) => format!("[{}]", rest.split(']').next().unwrap_or_default()),
        None => authority.split(':').next().unwrap_or_default().to_owned(),
    }
}

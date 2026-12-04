pub mod completions;
pub mod owners;
pub mod settings;
pub mod themes;
pub mod unlocks;

use std::collections::BTreeMap;

use laravel::prelude::*;
use serde::Serialize;

use crate::actions::installation::{self, THEMES, ThemeBuild};
use crate::config::frontend::Frontend;
use crate::http::middleware::is_unlocked;
use crate::models::Settings;
use crate::support::Data;

#[derive(Serialize)]
pub struct Installer {
    installed: bool,
    unlocked: bool,
    in_progress: bool,
    #[serde(flatten)]
    details: Option<Details>,
}

#[derive(Serialize)]
pub struct Details {
    settings: BTreeMap<&'static str, String>,
    theme: Theme,
    owner: Option<Owner>,
    hotel_url: String,
}

#[derive(Serialize)]
pub struct Theme {
    current: String,
    options: [&'static str; 3],
    build: ThemeBuild,
    rebuilds: bool,
}

#[derive(Serialize)]
pub struct Owner {
    username: String,
    claimable: bool,
}

pub async fn show(session: Session, request: Request) -> laravel::Result<Json<Data<Installer>>> {
    let ip = request.ip().to_string();
    let installed = installation::is_complete().await?;
    let unlocked = is_unlocked(&session, &ip).await?;

    Ok(Json(Data::new(Installer {
        installed,
        unlocked,
        in_progress: !installed && installation::claimed_by_another(&ip).await?,
        details: if unlocked { Some(details().await?) } else { None },
    })))
}

async fn details() -> laravel::Result<Details> {
    let stored = Settings::load().await?;

    Ok(Details {
        settings: settings::KEYS
            .into_iter()
            .map(|key| (key, stored.get(key).unwrap_or_default().to_owned()))
            .collect(),
        theme: Theme {
            current: stored.get("theme").unwrap_or("dusk").to_owned(),
            options: THEMES,
            build: installation::theme_build().await?,
            rebuilds: installation::rebuilds(),
        },
        owner: installation::owner().await?.map(|owner| Owner {
            username: owner.username,
            claimable: owner.claimable,
        }),
        hotel_url: laravel::config().section::<Frontend>().origin(),
    })
}

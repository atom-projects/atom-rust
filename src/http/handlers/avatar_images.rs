use laravel::config::Section;
use laravel::prelude::*;

use crate::config::avatar_imager::AvatarImagerConfig;
use crate::models::{Settings, User};
use crate::support::avatar_images::{self, Pose};

const DEFAULT_FIGURE: &str = "hr-100-61.hd-180-1.ch-210-66.lg-270-110.sh-305-62";

#[laravel::query]
pub struct AvatarQuery {
    figure: Option<String>,
    size: Option<String>,
    gesture: Option<String>,
    direction: Option<String>,
    head_direction: Option<String>,
    action: Option<String>,
    frame: Option<String>,
    headonly: Option<String>,
}

pub async fn show(config: Section<AvatarImagerConfig>, Query(query): Query<AvatarQuery>) -> laravel::Result<Response> {
    if !config.is_enabled() {
        laravel::abort!(404);
    }

    let look = query.figure.as_deref().unwrap_or_default();
    let figure = look.strip_suffix('.').unwrap_or(look);
    let wearer_gender = match avatar_images::is_drawable(figure) {
        true => wearer_gender(look).await?,
        false => None,
    };

    let (figure, gender, cache_control) = match wearer_gender {
        Some(gender) if gender.eq_ignore_ascii_case("f") => (figure.to_owned(), "f", "public, max-age=86400"),
        Some(_) => (figure.to_owned(), "m", "public, max-age=86400"),
        None => (start_look().await?, "m", "no-store"),
    };

    let pose = Pose {
        size: text(&query.size),
        gesture: text(&query.gesture),
        direction: text(&query.direction),
        head_direction: text(&query.head_direction),
        action: text(&query.action),
        frame: text(&query.frame),
        headonly: text(&query.headonly),
    };
    let url = avatar_images::signed_url(&config, &figure, gender, &pose);

    Ok(Redirect::to(url)
        .with_header("cache-control", cache_control)
        .into_response())
}

async fn wearer_gender(look: &str) -> laravel::Result<Option<String>> {
    let wearer = User::query().filter(User::look.eq(look)).first().await?;

    Ok(wearer.and_then(|user| user.gender))
}

async fn start_look() -> laravel::Result<String> {
    let settings = Settings::load().await?;
    let figure = settings.get("start_look").unwrap_or_default();

    Ok(match avatar_images::is_drawable(figure) {
        true => figure.to_owned(),
        false => DEFAULT_FIGURE.to_owned(),
    })
}

fn text(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or_default()
}

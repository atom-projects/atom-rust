use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::config::avatar_imager::AvatarImagerConfig;

const DEFAULT_DIRECTION: u32 = 2;
const GESTURES: [&str; 5] = ["nrm", "sml", "sad", "agr", "srp"];
const POSTURES: [&str; 4] = ["std", "sit", "lay", "wlk"];

#[derive(Default)]
pub struct Pose<'a> {
    pub size: &'a str,
    pub gesture: &'a str,
    pub direction: &'a str,
    pub head_direction: &'a str,
    pub action: &'a str,
    pub frame: &'a str,
    pub headonly: &'a str,
}

pub fn is_drawable(figure: &str) -> bool {
    figure
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
        && figure.len() <= 240
        && figure.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || matches!(character, '.' | '-')
        })
        && !figure.contains("..")
        && !figure.ends_with('.')
        && !figure.ends_with('-')
}

pub fn signed_url(config: &AvatarImagerConfig, figure: &str, gender: &str, pose: &Pose) -> String {
    let version = config.version;
    let variant = variant(gender, pose);
    let signature = signature(config.secret(), &format!("v{version}/{figure}/{variant}"));

    let base = config.url.trim_end_matches('/');
    let base = match base.starts_with('/') {
        true => format!("{}{base}", laravel::config().app.url.as_str().trim_end_matches('/')),
        false => base.to_owned(),
    };

    format!("{base}/v{version}/{figure}/{signature}.{variant}.png")
}

fn variant(gender: &str, pose: &Pose) -> String {
    let size = if matches!(pose.size, "s" | "l") { pose.size } else { "m" };
    let gesture = if GESTURES.contains(&pose.gesture) {
        pose.gesture
    } else {
        "nrm"
    };
    let body_direction = direction(pose.direction);
    let mut head_direction = direction(pose.head_direction);
    let actions: Vec<&str> = pose.action.split(',').collect();
    let animated = pose.frame.is_empty() && matches!(actions[0], "wlk" | "wav");

    let (mut posture, mut expression, mut hand_item) = ("std".to_owned(), "none", 0);
    for action in actions {
        let token = action.to_lowercase();

        if POSTURES.contains(&token.as_str()) {
            posture = token;
        } else if let Some(found) = expression_for(&token) {
            expression = found;
        } else if let Some(item) = carried_item(&token) {
            hand_item = item;
        }
    }

    if !animated && pose.headonly == "1" {
        return format!("{gender}-{size}-head-{head_direction}-{head_direction}-std-none-{gesture}-0-0-0-still");
    }

    // Habbo draws head directions 0, 1 and 2 as 6, 5 and 4 on a body facing 4, 5 or 6...
    if (4..=6).contains(&body_direction) && head_direction <= 2 {
        head_direction = 6 - head_direction;
    }

    let frames = if animated { "anim" } else { "still" };

    format!(
        "{gender}-{size}-full-{body_direction}-{head_direction}-{posture}-{expression}-{gesture}-0-0-{hand_item}-{frames}"
    )
}

fn direction(value: &str) -> u32 {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return DEFAULT_DIRECTION;
    }

    let last_three = &value[value.len().saturating_sub(3)..];

    last_three
        .parse::<u32>()
        .map_or(DEFAULT_DIRECTION, |direction| direction % 8)
}

fn expression_for(token: &str) -> Option<&'static str> {
    match token {
        "wav" => Some("wave"),
        "blw" => Some("kiss"),
        "lgh" => Some("laugh"),
        _ => None,
    }
}

fn carried_item(token: &str) -> Option<u32> {
    let digits = token.strip_prefix("crr=")?;

    (!digits.is_empty() && digits.len() <= 5 && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

fn signature(secret: &str, message: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts any key length");
    mac.update(message.as_bytes());

    hex::encode(mac.finalize().into_bytes())[..16].to_owned()
}

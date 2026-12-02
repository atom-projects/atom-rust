use std::io::Cursor;
use std::path::Path;

use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use image::codecs::gif::GifEncoder;
use image::{Frame, ImageFormat, ImageReader, Limits};
use laravel::db::{self, col};
use laravel::errors::Status;
use laravel::model::create;

use crate::models::{DrawnBadge, Settings, User};
use crate::support::php;

const WIDTH: u16 = 40;
const HEIGHT: u16 = 40;
const MAX_BYTES: usize = 40_960;
/// A 40x40 RGBA badge needs 6,400 bytes, so this leaves room for the decoder but stops a frame that claims to be larger.
const MAX_DECODED_BYTES: u64 = 1024 * 1024;

const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

#[derive(Debug, thiserror::Error, Status)]
pub enum BadgePurchaseError {
    #[error("Insufficient {0}.")]
    #[status(400)]
    InsufficientFunds(String),
    #[error("Badges path not configured.")]
    #[status(500)]
    PathNotConfigured,
    #[error("Failed to save badge file.")]
    #[status(500)]
    SaveFailed,
    #[error("You must be offline to buy a badge.")]
    #[status(400)]
    Online,
}

#[derive(Debug, PartialEq, Eq)]
pub enum BadgeImageProblem {
    NotBase64,
    TooLarge,
    NotABadgeGif,
}

/// Checks the submitted image the way PHP's `getimagesizefromstring` sees it.
pub fn inspect(badge_data: &str) -> Result<(), BadgeImageProblem> {
    let bytes = decode(badge_data).ok_or(BadgeImageProblem::NotBase64)?;

    if bytes.len() > MAX_BYTES {
        return Err(BadgeImageProblem::TooLarge);
    }

    let is_badge_gif = bytes.len() >= 10
        && bytes.starts_with(b"GIF")
        && u16::from_le_bytes([bytes[6], bytes[7]]) == WIDTH
        && u16::from_le_bytes([bytes[8], bytes[9]]) == HEIGHT;

    if is_badge_gif {
        Ok(())
    } else {
        Err(BadgeImageProblem::NotABadgeGif)
    }
}

/// Re-encodes and stores the badge, then charges for it and records it in one transaction.
pub async fn create(user: &User, badge_data: &str, name: &str, description: &str) -> laravel::Result<DrawnBadge> {
    // Plus writes its own copy of the balance back when the player leaves the hotel, which would undo the charge.
    if user.online.unwrap_or_default() {
        return Err(BadgePurchaseError::Online.into());
    }

    let settings = Settings::load().await?;
    let path = store_image(&settings, user, decode(badge_data)).await?;

    let user_id = user.id;
    let cost = settings.get("drawbadge_currency_value").map_or(150, php::int);
    let currency = settings.get("drawbadge_currency_type").unwrap_or("credits").to_owned();
    let badge_url = format!(
        "{}/{}",
        settings.get("badges_path").unwrap_or("/badges/").trim_end_matches('/'),
        file_name(&path)
    );

    let badge = db::transaction(async |_| {
        if !charge(user_id, &currency, cost).await? {
            return Err(BadgePurchaseError::InsufficientFunds(currency.clone()).into());
        }

        create!(DrawnBadge {
            user_id,
            badge_path: &path,
            badge_url: &badge_url,
            badge_name: name,
            badge_desc: description,
        })
        .await
    })
    .await;

    if badge.is_err() {
        remove(&path).await;
    }

    badge
}

fn decode(badge_data: &str) -> Option<Vec<u8>> {
    let encoded: String = strip_data_url(badge_data)
        .chars()
        .filter(|character| !matches!(character, ' ' | '\t' | '\r' | '\n'))
        .collect();

    BASE64.decode(encoded).ok()
}

fn strip_data_url(value: &str) -> &str {
    let Some(rest) = value
        .get(..11)
        .filter(|prefix| prefix.eq_ignore_ascii_case("data:image/"))
        .map(|_| &value[11..])
    else {
        return value;
    };
    let subtype = rest
        .bytes()
        .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        .count();

    match rest[subtype..].get(..8) {
        Some(marker) if subtype > 0 && marker.eq_ignore_ascii_case(";base64,") => &rest[subtype + 8..],
        _ => value,
    }
}

async fn store_image(settings: &Settings, user: &User, bytes: Option<Vec<u8>>) -> laravel::Result<String> {
    let directory = settings.get("badge_path_filesystem").unwrap_or_default();
    let (Some(bytes), true) = (bytes, is_writable_directory(directory).await) else {
        return Err(BadgePurchaseError::PathNotConfigured.into());
    };

    let gif = laravel::task::spawn_blocking(move || normalize(&bytes))
        .await
        .ok()
        .flatten()
        .ok_or(BadgePurchaseError::SaveFailed)?;
    let path = format!(
        "{}/{}_{}.gif",
        directory.trim_end_matches('/'),
        user.id,
        laravel::str::ulid()
    );

    if tokio::fs::write(&path, gif).await.is_err() {
        remove(&path).await;

        return Err(BadgePurchaseError::SaveFailed.into());
    }

    Ok(path)
}

async fn is_writable_directory(directory: &str) -> bool {
    if directory.is_empty() {
        return false;
    }

    tokio::fs::metadata(directory)
        .await
        .is_ok_and(|metadata| metadata.is_dir() && !metadata.permissions().readonly())
}

/// Keeps only the first frame's pixels, so nothing else from the upload reaches the badge folder.
fn normalize(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(WIDTH.into());
    limits.max_image_height = Some(HEIGHT.into());
    limits.max_alloc = Some(MAX_DECODED_BYTES);

    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Gif);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let mut gif = Vec::new();

    GifEncoder::new(&mut gif)
        .encode_frame(Frame::new(image.to_rgba8()))
        .ok()?;

    Some(gif)
}

async fn charge(user_id: i32, currency: &str, cost: i64) -> laravel::Result<bool> {
    let Some(currency_type) = currency_type(currency) else {
        return Ok(false);
    };
    if cost <= 0 {
        return Ok(true);
    }

    db::table("users")
        .filter(col("id").eq(user_id))
        .lock_for_update()
        .value::<i32>("id")
        .await?;

    let charged = match currency_type {
        None => {
            db::table("users")
                .filter(col("id").eq(user_id) & col("credits").ge(cost))
                .decrement("credits", cost)
                .await?
        }
        Some(currency_type) => {
            db::table("user_currencies")
                .filter(col("user_id").eq(user_id) & col("type").eq(currency_type) & col("amount").ge(cost))
                .decrement("amount", cost)
                .await?
        }
    };

    Ok(charged == 1)
}

/// The `user_currencies` type of a currency name, `None` for credits on `users`, and nothing for an unknown name.
fn currency_type(currency: &str) -> Option<Option<i32>> {
    match currency.to_lowercase().as_str() {
        "credits" => Some(None),
        "duckets" => Some(Some(0)),
        "diamonds" => Some(Some(5)),
        "points" => Some(Some(103)),
        _ => None,
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

async fn remove(path: &str) {
    if let Err(error) = tokio::fs::remove_file(path).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::error!(path, %error, "Failed to remove a drawn badge file.");
    }
}

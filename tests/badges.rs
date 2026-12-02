use std::io::Cursor;
use std::path::PathBuf;

use app::http::handlers::{badges, tickets};
use app::models::{DrawnBadge, User};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::codecs::gif::GifEncoder;
use image::{Frame, ImageDecoder, Rgba, RgbaImage};
use laravel::db::{self, col, values};
use laravel::testing::prelude::*;

fn gif(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let image = RgbaImage::from_pixel(width, height, Rgba([200, 30, 30, 255]));
    GifEncoder::new(&mut bytes).encode_frame(Frame::new(image)).unwrap();

    bytes
}

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);

    bytes
}

fn data_url(bytes: &[u8]) -> String {
    format!("data:image/gif;base64,{}", STANDARD.encode(bytes))
}

fn purchase(bytes: &[u8]) -> serde_json::Value {
    json!({
        "badge_data": data_url(bytes),
        "badge_name": "My Badge",
        "badge_description": "A hand drawn badge",
    })
}

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .upsert(values! { key: key, value: value, comment: "" }, ["key"], ["value"])
        .await?;

    app::models::Settings::forget().await?;

    Ok(())
}

async fn badge_directory() -> laravel::Result<PathBuf> {
    let directory = std::env::temp_dir().join(format!("atom-badges-{}", laravel::str::ulid()));
    std::fs::create_dir_all(&directory)?;

    set_setting("badge_path_filesystem", directory.to_str().unwrap()).await?;
    set_setting("drawbadge_currency_value", "150").await?;
    set_setting("drawbadge_currency_type", "credits").await?;

    Ok(directory)
}

fn files_in(directory: &PathBuf) -> Vec<PathBuf> {
    std::fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

async fn credits(user: &User) -> laravel::Result<Option<i32>> {
    Ok(User::find_or_fail(user.id).await?.credits)
}

#[laravel::test]
async fn guests_cannot_see_or_buy_badges(app: Application) -> laravel::Result<()> {
    app.get(route!(badges::index)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.post(route!(badges::store)?)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_see_the_badge_price(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get(route!(badges::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "cost": 150, "currency": "credits" } }));

    set_setting("drawbadge_currency_value", "25").await?;
    set_setting("drawbadge_currency_type", "Diamonds").await?;

    app.get(route!(badges::index)?)
        .acting_as(&player)
        .await
        .assert_exact_json(json!({ "data": { "cost": 25, "currency": "Diamonds" } }));

    Ok(())
}

#[laravel::test]
async fn buying_a_badge_charges_credits_and_stores_a_normalized_gif(app: Application) -> laravel::Result<()> {
    let directory = badge_directory().await?;
    let player = User::factory().create().credits(1000).await?;
    let mut upload = gif(40, 40);
    upload.extend_from_slice(b"trailing bytes after the gif");

    let response = app
        .post(route!(badges::store)?)
        .acting_as(&player)
        .json(json!({
            "badge_data": data_url(&upload),
            "badge_name": "../../My Badge",
            "badge_description": "A hand drawn badge",
        }))
        .await;
    response.assert_created();

    let badge = DrawnBadge::query()
        .filter(DrawnBadge::user_id.eq(player.id))
        .first_or_fail()
        .await?;
    let file_name = PathBuf::from(&badge.badge_path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();

    assert_eq!(badge.badge_name, "../../My Badge");
    assert_eq!(badge.badge_desc, "A hand drawn badge");
    assert!(!badge.published);
    assert!(file_name.starts_with(&format!("{}_", player.id)) && file_name.ends_with(".gif"));
    assert_eq!(PathBuf::from(&badge.badge_path), directory.join(&file_name));
    assert_eq!(badge.badge_url, format!("/badges/{file_name}"));
    response.assert_exact_json(json!({ "data": { "badge_url": format!("http://localhost:8000/badges/{file_name}") } }));
    assert_eq!(credits(&player).await?, Some(850));

    let stored = std::fs::read(&badge.badge_path)?;
    assert_ne!(stored, upload);
    let decoder = image::codecs::gif::GifDecoder::new(Cursor::new(&stored)).unwrap();
    assert_eq!(decoder.dimensions(), (40, 40));
    assert_eq!(files_in(&directory).len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_badge_url_follows_the_badges_path_setting(app: Application) -> laravel::Result<()> {
    badge_directory().await?;
    set_setting("badges_path", "https://cdn.example.com/c_images/album1584/").await?;
    let player = User::factory().create().credits(1000).await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_created()
        .assert_json_path_where("data.badge_url", |url: String| {
            url.starts_with(&format!("https://cdn.example.com/c_images/album1584/{}_", player.id))
        });

    Ok(())
}

#[laravel::test]
async fn other_currencies_are_charged_from_user_currencies(app: Application) -> laravel::Result<()> {
    badge_directory().await?;
    set_setting("drawbadge_currency_type", "Duckets").await?;
    let player = User::factory().create().credits(1000).await?;
    db::table("user_currencies")
        .insert(values! { user_id: player.id, "type": 0, amount: 200 })
        .await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_created();

    let duckets: Option<i32> = db::table("user_currencies")
        .filter(col("user_id").eq(player.id) & col("type").eq(0))
        .value("amount")
        .await?;
    assert_eq!(duckets, Some(50));
    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn a_buyer_without_enough_credits_is_rejected_and_no_file_is_left(app: Application) -> laravel::Result<()> {
    let directory = badge_directory().await?;
    let player = User::factory().create().credits(100).await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_bad_request()
        .assert_exact_json(json!({ "code": "badge_purchase_failed", "message": "Insufficient credits." }));

    app.assert_database_count("website_drawbadges", 0).await;
    assert!(files_in(&directory).is_empty());
    assert_eq!(credits(&player).await?, Some(100));

    Ok(())
}

#[laravel::test]
async fn an_unknown_currency_cannot_pay_for_a_badge(app: Application) -> laravel::Result<()> {
    badge_directory().await?;
    set_setting("drawbadge_currency_type", "gold").await?;
    let player = User::factory().create().credits(1000).await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_bad_request()
        .assert_json_path("message", "Insufficient gold.");

    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn a_missing_badge_folder_fails_without_charging(app: Application) -> laravel::Result<()> {
    set_setting("badge_path_filesystem", "/does/not/exist").await?;
    let player = User::factory().create().credits(1000).await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_internal_server_error()
        .assert_exact_json(json!({
            "code": "badge_purchase_failed",
            "message": "The request could not be completed.",
        }));

    app.assert_database_count("website_drawbadges", 0).await;
    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn every_field_is_required(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["badge_data", "badge_name", "badge_description"]);

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(json!({
            "badge_data": data_url(&gif(40, 40)),
            "badge_name": "a".repeat(256),
            "badge_description": "b".repeat(256),
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["badge_name", "badge_description"])
        .assert_valid(&["badge_data"]);

    Ok(())
}

#[laravel::test]
async fn the_badge_image_must_be_a_small_40_by_40_gif(app: Application) -> laravel::Result<()> {
    badge_directory().await?;
    let player = User::factory().create().credits(1000).await?;
    let mut too_large = gif(40, 40);
    too_large.resize(40_961, 0);

    let cases = [
        (
            "data:image/gif;base64,not base64!".to_owned(),
            "The badge image is not valid base64 data.",
        ),
        (data_url(&too_large), "The badge image is too large."),
        (data_url(b"not a gif"), "The badge must be a 40x40 GIF image."),
        (data_url(&gif(41, 40)), "The badge must be a 40x40 GIF image."),
        (data_url(&png_header(40, 40)), "The badge must be a 40x40 GIF image."),
    ];

    for (badge_data, message) in cases {
        app.post(route!(badges::store)?)
            .acting_as(&player)
            .json(json!({
                "badge_data": badge_data,
                "badge_name": "My Badge",
                "badge_description": "A hand drawn badge",
            }))
            .await
            .assert_unprocessable()
            .assert_invalid_messages(&[("badge_data", message)]);
    }

    app.assert_database_count("website_drawbadges", 0).await;
    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn plain_base64_without_a_data_url_prefix_is_accepted(app: Application) -> laravel::Result<()> {
    badge_directory().await?;
    let player = User::factory().create().credits(1000).await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(json!({
            "badge_data": STANDARD.encode(gif(40, 40)),
            "badge_name": "My Badge",
            "badge_description": "A hand drawn badge",
        }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn a_corrupt_gif_cannot_charge_or_leave_a_file(app: Application) -> laravel::Result<()> {
    let directory = badge_directory().await?;
    let player = User::factory().create().credits(1000).await?;
    let mut corrupt = gif(40, 40)[..13].to_vec();
    corrupt.extend_from_slice(b"garbage");

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&corrupt))
        .await
        .assert_internal_server_error()
        .assert_json_path("code", "badge_purchase_failed");

    assert!(files_in(&directory).is_empty());
    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn a_frame_larger_than_the_badge_is_rejected_without_charging(app: Application) -> laravel::Result<()> {
    let directory = badge_directory().await?;
    let player = User::factory().create().credits(1000).await?;
    let mut oversized = gif(2000, 2000);
    oversized[6..10].copy_from_slice(&[40, 0, 40, 0]);
    assert!(oversized.len() < 40_960);

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&oversized))
        .await
        .assert_internal_server_error()
        .assert_json_path("code", "badge_purchase_failed");

    app.assert_database_count("website_drawbadges", 0).await;
    assert!(files_in(&directory).is_empty());
    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn online_players_cannot_buy_a_badge(app: Application) -> laravel::Result<()> {
    let directory = badge_directory().await?;
    let player = User::factory().online().create().credits(1000).await?;

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(purchase(&gif(40, 40)))
        .await
        .assert_bad_request()
        .assert_exact_json(json!({
            "code": "badge_purchase_failed",
            "message": "You must be offline to buy a badge.",
        }));

    app.assert_database_count("website_drawbadges", 0).await;
    assert!(files_in(&directory).is_empty());
    assert_eq!(credits(&player).await?, Some(1000));

    Ok(())
}

#[laravel::test]
async fn other_limited_routes_do_not_use_up_the_badge_limit(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for _ in 0..10 {
        app.post(route!(tickets::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn badge_purchases_are_throttled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for _ in 0..10 {
        app.post(route!(badges::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }

    app.post(route!(badges::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_too_many_requests();

    Ok(())
}

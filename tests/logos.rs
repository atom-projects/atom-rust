use std::path::PathBuf;

use app::config::logos::LogoConfig;
use app::http::handlers::logos;
use app::models::User;
use laravel::db::{self, col, values};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;

fn app_with_logo_folder() -> Application {
    let directory = std::env::temp_dir().join(format!("atom-logos-{}", laravel::str::ulid()));

    app::testing::configure()
        .with_env("GENERATED_LOGO_PATH", directory.to_str().unwrap())
        .create()
}

fn logo_folder() -> PathBuf {
    laravel::config().section::<LogoConfig>().directory()
}

async fn designer() -> laravel::Result<User> {
    db::table("website_permissions")
        .insert(values! { permission: "generate_logo", min_rank: "4" })
        .await?;

    User::factory().ranked(4).create().await
}

async fn cms_logo() -> laravel::Result<Option<String>> {
    db::table("website_settings")
        .filter(col("key").eq("cms_logo"))
        .value("value")
        .await
}

fn files_in(directory: &PathBuf) -> Vec<PathBuf> {
    std::fs::read_dir(directory)
        .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
        .unwrap_or_default()
}

#[laravel::test(app = app_with_logo_folder)]
async fn guests_cannot_upload_a_logo(app: Application) -> laravel::Result<()> {
    app.post(route!(logos::store)?)
        .header("accept", "application/json")
        .attach("logo", Attachment::fake_image("logo.png", 200, 80))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = app_with_logo_folder)]
async fn players_without_the_permission_cannot_upload_a_logo(app: Application) -> laravel::Result<()> {
    designer().await?;
    let player = User::factory().ranked(3).create().await?;

    app.post(route!(logos::store)?)
        .acting_as(&player)
        .header("accept", "application/json")
        .attach("logo", Attachment::fake_image("logo.png", 200, 80))
        .await
        .assert_forbidden();

    assert!(files_in(&logo_folder()).is_empty());
    assert_eq!(cms_logo().await?, None);

    Ok(())
}

#[laravel::test(app = app_with_logo_folder)]
async fn a_logo_is_stored_under_a_new_name_and_becomes_the_cms_logo(app: Application) -> laravel::Result<()> {
    let player = designer().await?;

    let response = app
        .post(route!(logos::store)?)
        .acting_as(&player)
        .header("accept", "application/json")
        .attach("logo", Attachment::fake_image("../../evil.png", 200, 80))
        .await;
    response.assert_ok();

    let stored = files_in(&logo_folder());
    assert_eq!(stored.len(), 1);
    let file_name = stored[0].file_name().unwrap().to_string_lossy().into_owned();
    let (identifier, extension) = file_name.split_once('.').unwrap();
    assert_eq!(identifier.len(), 36);
    assert_eq!(extension, "png");

    let public_path = format!("/assets/images/generated-logos/{file_name}");
    response.assert_exact_json(json!({ "data": { "url": format!("http://localhost:8000{public_path}") } }));
    assert_eq!(cms_logo().await?, Some(public_path));

    Ok(())
}

#[laravel::test(app = app_with_logo_folder)]
async fn a_new_logo_replaces_the_previous_generated_logo(app: Application) -> laravel::Result<()> {
    let player = designer().await?;
    let folder = logo_folder();
    std::fs::create_dir_all(&folder)?;
    let previous = "0b6e1c3a-6f5d-4a8e-9c2b-1d2e3f4a5b6c.gif";
    std::fs::write(folder.join(previous), b"old")?;
    std::fs::write(folder.join("keep.png"), b"not generated")?;
    db::table("website_settings")
        .insert(values! {
            key: "cms_logo",
            value: format!("/assets/images/generated-logos/{previous}"),
            comment: "CMS logo path",
        })
        .await?;

    app.post(route!(logos::store)?)
        .acting_as(&player)
        .header("accept", "application/json")
        .attach("logo", Attachment::fake_image("logo.png", 200, 80))
        .await
        .assert_ok();

    assert!(!folder.join(previous).exists());
    assert!(folder.join("keep.png").exists());
    let logo_rows = db::table("website_settings")
        .filter(col("key").eq("cms_logo"))
        .count()
        .await?;
    assert_eq!(logo_rows, 1);

    Ok(())
}

#[laravel::test(app = app_with_logo_folder)]
async fn the_logo_must_be_a_small_image(app: Application) -> laravel::Result<()> {
    let player = designer().await?;
    let mut too_large = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x10\0\0\0\x10\x08\x06\0\0\0".to_vec();
    too_large.resize(1025 * 1024, 0);

    let uploads = [
        Attachment::from_data(b"just some text".to_vec(), "logo.png"),
        Attachment::from_data(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>".to_vec(), "logo.svg"),
        Attachment::from_data(too_large, "logo.png"),
    ];

    app.post(route!(logos::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["logo"]);

    for upload in uploads {
        app.post(route!(logos::store)?)
            .acting_as(&player)
            .header("accept", "application/json")
            .attach("logo", upload)
            .await
            .assert_unprocessable()
            .assert_invalid(&["logo"]);
    }

    assert!(files_in(&logo_folder()).is_empty());

    Ok(())
}

#[laravel::test(app = app_with_logo_folder)]
async fn logo_uploads_are_throttled(app: Application) -> laravel::Result<()> {
    let player = designer().await?;

    for _ in 0..10 {
        app.post(route!(logos::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_unprocessable();
    }

    app.post(route!(logos::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_too_many_requests();

    Ok(())
}

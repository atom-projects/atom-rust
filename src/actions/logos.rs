use std::path::Path;

use laravel::cache;
use laravel::db::{self, values};
use laravel::http::UploadedFile;
use laravel::prelude::*;

use crate::config::logos::LogoConfig;
use crate::models::Settings;

const PUBLIC_DIRECTORY: &str = "/assets/images/generated-logos";
const EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// Stores the logo under a new name, makes it the `cms_logo` setting and removes the generated logo it replaces.
pub async fn replace(logo: &UploadedFile) -> laravel::Result<String> {
    cache::lock("generated-logo-replacement", 10.seconds())?
        .block(5.seconds())
        .get(async || store(logo).await)
        .await
}

async fn store(logo: &UploadedFile) -> laravel::Result<String> {
    let extension = logo
        .extension()
        .filter(|extension| EXTENSIONS.contains(extension))
        .ok_or_else(|| laravel::Error::msg("The generated logo has an unsupported image type."))?;

    let directory = laravel::config().section::<LogoConfig>().directory();
    tokio::fs::create_dir_all(&directory).await?;

    let previous = Settings::load()
        .await?
        .get("cms_logo")
        .and_then(managed_file_name)
        .map(|file_name| directory.join(file_name));
    let file_name = format!("{}.{extension}", laravel::str::uuid());
    let stored = directory.join(&file_name);
    let public_path = format!("{PUBLIC_DIRECTORY}/{file_name}");

    tokio::fs::copy(logo.path(), &stored).await?;

    let saved = db::table("website_settings")
        .upsert(
            values! { key: "cms_logo", value: &public_path, comment: "CMS logo path" },
            ["key"],
            ["value", "comment"],
        )
        .await;
    if let Err(error) = saved {
        delete(&stored, "new").await;

        return Err(error);
    }

    if let Some(previous) = previous.filter(|previous| *previous != stored) {
        delete(&previous, "previous").await;
    }

    Ok(public_path)
}

/// Only files this action created may be deleted, so the name must be a UUID with an image extension.
fn managed_file_name(cms_logo: &str) -> Option<String> {
    let relative = cms_logo.replace('\\', "/");
    let (directory, file_name) = relative.trim_start_matches('/').rsplit_once('/')?;
    let (identifier, extension) = file_name.rsplit_once('.')?;

    let is_managed = format!("/{directory}") == PUBLIC_DIRECTORY
        && is_uuid(identifier)
        && EXTENSIONS.contains(&extension.to_lowercase().as_str());

    is_managed.then(|| file_name.to_owned())
}

fn is_uuid(value: &str) -> bool {
    value.len() == 36
        && value.char_indices().all(|(index, character)| match index {
            8 | 13 | 18 | 23 => character == '-',
            _ => character.is_ascii_hexdigit(),
        })
}

async fn delete(path: &Path, kind: &str) {
    if let Err(error) = tokio::fs::remove_file(path).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(path = %path.display(), %error, "Unable to delete {kind} generated logo.");
    }
}

use std::path::PathBuf;

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct LogoConfig {
    #[env("GENERATED_LOGO_PATH")]
    pub path: Option<String>,
}

impl LogoConfig {
    /// The folder served at `/assets/images/generated-logos`, by default inside `public`.
    pub fn directory(&self) -> PathBuf {
        match self.path.as_deref().filter(|path| !path.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => laravel::config().app.public_path("assets/images/generated-logos"),
        }
    }
}

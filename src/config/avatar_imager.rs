use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct AvatarImagerConfig {
    #[env("AVATAR_IMAGER_SECRET")]
    pub secret: Option<String>,
    #[env("AVATAR_IMAGER_URL", default = "/avatars")]
    pub url: String,
    #[env("AVATAR_IMAGER_VERSION", default = 1)]
    pub version: u32,
}

impl AvatarImagerConfig {
    pub fn is_enabled(&self) -> bool {
        // The renderer counts the secret length in UTF-16 code units...
        let secret_length = self.secret().encode_utf16().count();

        secret_length >= 64 && (1..=999_999).contains(&self.version)
    }

    pub fn secret(&self) -> &str {
        self.secret.as_deref().unwrap_or_default()
    }
}

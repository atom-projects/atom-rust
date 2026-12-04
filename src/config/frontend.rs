use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Frontend {
    #[env("ATOM_FRONTEND_URL")]
    pub url: Option<String>,
    /// The shell command that rebuilds the Nuxt site after the owner picks a theme. It gets the theme as `ATOM_THEME`.
    #[env("THEME_BUILD_COMMAND")]
    pub build_command: Option<String>,
}

impl Frontend {
    pub fn origin(&self) -> String {
        let origin = self
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map_or_else(|| laravel::config().app.url.to_string(), str::to_owned);

        origin.trim_end_matches('/').to_owned()
    }
}

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Frontend {
    #[env("ATOM_FRONTEND_URL")]
    pub url: Option<String>,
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

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Account {
    #[env("ATOM_FRONTEND_URL")]
    pub frontend_url: Option<String>,

    #[env("PASSWORD_RESET_TOKEN_TIME", default = 15)]
    pub password_reset_minutes: i64,

    #[env("AUTH_PASSWORD_TIMEOUT", default = 10800)]
    pub password_timeout_seconds: i64,

    #[env("PAYPAL_CURRENCY", default = "USD")]
    pub storefront_currency: String,

    #[env("GOOGLE_RECAPTCHA_SECRET_KEY")]
    pub recaptcha_secret_key: Option<String>,

    #[env("TURNSTILE_SECRET_KEY")]
    pub turnstile_secret_key: Option<String>,
}

impl Account {
    /// A page of the Nuxt theme, as PHP `FrontendUrls` builds it.
    pub fn frontend_page(&self, path: &str) -> String {
        let app_url = laravel::config().app.url.clone();
        let origin = self
            .frontend_url
            .as_deref()
            .filter(|url| !url.trim().is_empty())
            .unwrap_or(&app_url);

        format!("{}{path}", origin.trim_end_matches('/'))
    }

    pub fn currency_code(&self) -> String {
        self.storefront_currency.trim().to_uppercase()
    }
}

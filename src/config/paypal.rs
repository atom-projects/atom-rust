use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Paypal {
    #[env("PAYPAL_MODE", default = "sandbox")]
    pub mode: String,

    #[env("PAYPAL_SANDBOX_CLIENT_ID")]
    pub sandbox_client_id: Option<String>,

    #[env("PAYPAL_SANDBOX_CLIENT_SECRET")]
    pub sandbox_client_secret: Option<String>,

    #[env("PAYPAL_LIVE_CLIENT_ID")]
    pub live_client_id: Option<String>,

    #[env("PAYPAL_LIVE_CLIENT_SECRET")]
    pub live_client_secret: Option<String>,

    #[env("PAYPAL_CURRENCY", default = "USD")]
    pub currency: String,

    #[env("PAYPAL_WEBHOOK_ID")]
    pub webhook_id: Option<String>,
}

impl Paypal {
    pub fn is_configured(&self) -> bool {
        let (client_id, client_secret) = match self.mode.as_str() {
            "sandbox" => (&self.sandbox_client_id, &self.sandbox_client_secret),
            "live" => (&self.live_client_id, &self.live_client_secret),
            _ => return false,
        };

        is_filled(client_id) && is_filled(client_secret)
    }

    pub fn currency_code(&self) -> String {
        self.currency.trim().to_uppercase()
    }
}

fn is_filled(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|value| !value.trim().is_empty())
}

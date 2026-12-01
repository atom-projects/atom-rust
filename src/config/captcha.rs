use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Captcha {
    #[env("GOOGLE_RECAPTCHA_SECRET_KEY")]
    pub recaptcha_secret: Option<String>,
    #[env("TURNSTILE_SECRET_KEY")]
    pub turnstile_secret: Option<String>,
}

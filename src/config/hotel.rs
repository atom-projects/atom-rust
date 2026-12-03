use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Captcha {
    #[env("GOOGLE_RECAPTCHA_SITE_KEY")]
    pub recaptcha_site_key: Option<String>,

    #[env("TURNSTILE_SITE_KEY")]
    pub turnstile_site_key: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Clients {
    #[env("FLASH_CLIENT_ENABLED", default = false)]
    pub flash_enabled: bool,

    #[env("AIR_CLIENT_ENABLED", default = false)]
    pub air_enabled: bool,
}

#[derive(Debug, Clone, Section)]
pub struct Reactions {
    #[env("ARTICLE_REACTIONS", separator = ",", default = default_reactions())]
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Localization {
    #[env("APP_LOCALE", default = "en")]
    pub fallback: String,

    #[env("APP_LOCALES", separator = ",", default = default_locales())]
    pub available: Vec<String>,
}

fn default_reactions() -> Vec<String> {
    "bad,crying,good,happy,taut,impatient,inlove,laugh,proud,wow,shameful,shameless,sleeping,smile,tongue,wink,\
     disgusted,angry,lgbt,heart2,bobba,poop,like,unlike,fire,eyes,crown,star,heart"
        .split(',')
        .map(String::from)
        .collect()
}

fn default_locales() -> Vec<String> {
    ["br", "da", "de", "en", "es", "fi", "fr", "it", "nl", "no", "se", "tr"]
        .map(String::from)
        .to_vec()
}

/// The site name that PHP Atom CMS reads as `habbo.site.default_name`.
#[derive(Debug, Clone, Section)]
pub struct Site {
    #[env("APP_NAME", default = "Atom CMS")]
    pub name: String,
}

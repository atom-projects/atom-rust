use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct ClientConfig {
    #[env("NITRO_CLIENT_PATH", default = "/client/html5/nitro-client")]
    pub nitro_path: String,
    #[env("FLASH_CLIENT_ENABLED", default = false)]
    pub flash_enabled: bool,
    #[env("AIR_CLIENT_ENABLED", default = false)]
    pub air_enabled: bool,
}

#[derive(Debug, Clone, Section)]
pub struct FlashConfig {
    #[env("EMULATOR_IP", default = "127.0.0.1")]
    pub host: String,
    #[env("EMULATOR_PORT", default = 3000)]
    pub port: u16,
    #[env("SWF_BASE_PATH")]
    pub swf_base_path: Option<String>,
    #[env("PRODUCTION_FOLDER")]
    pub production_folder: Option<String>,
    #[env("HABBO_SWF", default = "Habbo.swf")]
    pub habbo_swf: String,
    #[env("EXTERNAL_PRODUCTDATA")]
    pub external_productdata: Option<String>,
    #[env("EXTERNAL_FURNIDATA")]
    pub external_furnidata: Option<String>,
    #[env("EXTERNAL_TEXTS")]
    pub external_texts: Option<String>,
    #[env("EXTERNAL_VARIABLES")]
    pub external_variables: Option<String>,
    #[env("EXTERNAL_FIGUREDATA")]
    pub external_figuredata: Option<String>,
    #[env("EXTERNAL_FIGUREMAP")]
    pub external_figuremap: Option<String>,
    #[env("EXTERNAL_OVERRIDE_TEXTS")]
    pub external_override_texts: Option<String>,
    #[env("EXTERNAL_OVERRIDE_VARIABLES")]
    pub external_override_variables: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct VoteConfig {
    #[env("VOTE_SITE_ENABLED")]
    enabled: Option<bool>,
    #[env("FINDRETROS_ENABLED")]
    old_enabled: Option<bool>,
    #[env("VOTE_SITE_NAME")]
    name: Option<String>,
    #[env("FINDRETROS_NAME")]
    old_name: Option<String>,
}

impl VoteConfig {
    pub fn enabled(&self) -> bool {
        self.enabled.or(self.old_enabled).unwrap_or(false)
    }

    pub fn name(&self) -> &str {
        self.name.as_deref().or(self.old_name.as_deref()).unwrap_or("Example")
    }
}

#[derive(Debug, Clone, Section)]
pub struct IpDataConfig {
    #[env("IPDATA_API", default = "https://api.ipdata.co")]
    pub api: String,
}

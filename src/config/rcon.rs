use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct RconConfig {
    #[env("RCON_HOST")]
    pub host: Option<String>,
    #[env("RCON_PORT")]
    pub port: Option<u16>,
    #[env("RCON_CONNECT_TIMEOUT", default = 1.0)]
    pub connect_timeout_seconds: f64,
    #[env("RCON_READ_TIMEOUT", default = 2.0)]
    pub read_timeout_seconds: f64,
}

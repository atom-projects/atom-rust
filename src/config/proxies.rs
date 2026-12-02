use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Proxies {
    #[env("TRUSTED_PROXIES", separator = ",", default = Vec::new())]
    pub trusted: Vec<String>,
}

impl Proxies {
    pub fn addresses(&self) -> Vec<String> {
        self.trusted
            .iter()
            .map(|address| address.trim().to_owned())
            .filter(|address| !address.is_empty())
            .collect()
    }
}

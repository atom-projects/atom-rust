use std::collections::HashMap;

use laravel::model::model;

#[model(table = "website_settings")]
pub struct Setting {
    pub id: u64,
    pub key: String,
    pub value: String,
}

pub struct Settings(HashMap<String, String>);

impl Settings {
    pub async fn load() -> laravel::Result<Self> {
        let settings = Setting::all().await?;

        Ok(Self(
            settings
                .into_iter()
                .map(|setting| (setting.key, setting.value))
                .collect(),
        ))
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn is_enabled(&self, key: &str) -> bool {
        self.get(key) == Some("1")
    }
}

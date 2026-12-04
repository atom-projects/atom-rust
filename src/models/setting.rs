use std::collections::HashMap;

use laravel::cache;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;

use crate::models::User;
use crate::support::permissions;

const CACHE_KEY: &str = "settings:website";

#[model(table = "website_settings")]
pub struct Setting {
    pub id: u64,
    pub key: String,
    pub value: String,
    pub comment: String,
}

pub struct Settings(HashMap<String, String>);

impl Settings {
    pub async fn load() -> laravel::Result<Self> {
        let settings = cache::remember(CACHE_KEY, 1.minute(), async || {
            Ok(Setting::all()
                .await?
                .into_iter()
                .map(|setting| (setting.key, setting.value))
                .collect::<HashMap<_, _>>())
        })
        .await?;

        Ok(Self(settings))
    }

    pub async fn forget() -> laravel::Result<()> {
        cache::forget(CACHE_KEY).await?;

        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn is_enabled(&self, key: &str) -> bool {
        self.get(key) == Some("1")
    }

    pub fn is_truthy(&self, key: &str) -> bool {
        self.get(key).is_some_and(|value| !value.is_empty() && value != "0")
    }

    pub fn number(&self, key: &str) -> u32 {
        self.get(key).and_then(|value| value.trim().parse().ok()).unwrap_or(0)
    }

    pub async fn requires_two_factor(&self, user: &User) -> laravel::Result<bool> {
        if !self.is_truthy("force_staff_2fa") || user.has_two_factor() {
            return Ok(false);
        }

        Ok(permissions::rank(user).await? >= self.number("min_staff_rank"))
    }
}

#[factory(Setting)]
pub struct SettingFactory;

impl SettingFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Setting> {
        create!(Setting {
            key: fake.unique().slug(),
            value: "1",
            comment: "",
        })
    }
}

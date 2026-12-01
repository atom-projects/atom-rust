use laravel::validation::{Field, Message, RuleError, ValidationRule};

use crate::models::{FilteredWord, Settings};

pub struct Wordfilter;

impl ValidationRule for Wordfilter {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };

        let settings = Settings::load().await?;

        if !settings.is_enabled("website_wordfilter_enabled") {
            return Ok(());
        }

        let value = value.to_ascii_lowercase();
        let words = FilteredWord::query().pluck(FilteredWord::word).await?;

        if words
            .iter()
            .any(|word| !word.is_empty() && value.contains(word.as_str()))
        {
            return Err(field.reject(
                Message::new("You entered something that is not allowed on :hotel")
                    .with("hotel", settings.get("hotel_name").unwrap_or_default()),
            ));
        }

        Ok(())
    }
}

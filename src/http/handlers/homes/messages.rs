use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Field, Message, RuleError, ValidationRule};

use crate::actions::homes::strip_tags;
use crate::models::{HomePolicy, Settings, User, UserHomeMessage};

#[laravel::input]
#[validate(authorize(HomePolicy::leave_message, route("user")))]
pub struct LeaveMessage {
    #[validate(bail, required, min_length(1), max_length(500), WordFilter)]
    content: String,
}

pub struct WordFilter;

impl ValidationRule for WordFilter {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(value) = field.value.and_then(|value| value.as_str()) else {
            return Ok(());
        };
        let settings = Settings::load().await?;
        if !settings.is_enabled("website_wordfilter_enabled") {
            return Ok(());
        }

        let value = value.to_ascii_lowercase();
        let words: Vec<String> = db::table("website_wordfilter").pluck("word").await?;
        let is_filtered = words
            .iter()
            .any(|word| *word == value || (!word.is_empty() && value.contains(word.as_str())));

        if is_filtered {
            let hotel = settings.get("hotel_name").unwrap_or_default();

            return Err(
                field.reject(Message::new("You entered something that is not allowed on :hotel").with("hotel", hotel))
            );
        }

        Ok(())
    }
}

pub async fn store(
    Authenticated(author): Authenticated<User>,
    user: User,
    Valid(message): Valid<LeaveMessage>,
) -> laravel::Result<StatusCode> {
    let a_minute_ago = laravel::now().minus(1.minutes()).timestamp();
    let is_too_fast = UserHomeMessage::query()
        .filter(UserHomeMessage::user_id.eq(author.id) & UserHomeMessage::created_at.gt(a_minute_ago))
        .exists()
        .await?;

    if is_too_fast {
        return Err(laravel::abort_with(429, "You are sending messages too fast.").with_header("retry-after", "60"));
    }

    create!(UserHomeMessage {
        user_id: author.id,
        recipient_user_id: user.id,
        content: strip_tags(&message.content),
    })
    .await?;

    Ok(StatusCode::CREATED)
}

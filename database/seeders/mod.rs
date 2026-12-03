//! The default content of a fresh install, with the same rows as the PHP Atom CMS seeders. Each
//! seeder may run again without adding duplicates.

use laravel::db::{self, Values, col, seeder};
use laravel::time::Dates;

mod content;
mod help_center;
mod homes;
mod permissions;
mod settings;
mod shop;

pub use content::{
    website_articles, website_languages, website_maintenance_tasks, website_rare_values_categories, website_teams,
    website_wordfilter,
};
pub use help_center::{website_help_center_categories, website_rule_categories, website_rules};
pub use homes::{home_categories, home_items, user_homes};
pub use permissions::{housekeeping_permissions, website_permissions};
pub use settings::website_settings;
pub use shop::website_shop;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    website_settings().await?;
    website_languages().await?;
    website_permissions().await?;
    website_wordfilter().await?;
    website_maintenance_tasks().await?;
    website_articles().await?;
    website_teams().await?;
    website_shop().await?;
    website_rule_categories().await?;
    website_rules().await?;
    website_help_center_categories().await?;
    website_rare_values_categories().await?;
    housekeeping_permissions().await?;
    home_categories().await?;
    home_items().await?;
    user_homes().await?;

    Ok(())
}

fn now() -> String {
    laravel::now().format("%Y-%m-%d %H:%M:%S")
}

/// PHP `e()`: escapes text for HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

/// The highest PlusEMU role level, or 0 without roles.
async fn highest_rank() -> laravel::Result<i64> {
    Ok(db::query!("SELECT CAST(MAX(security_level) AS SIGNED) FROM roles")
        .scalar::<Option<i64>>()
        .await?
        .flatten()
        .unwrap_or(0))
}

/// Eloquent `firstOrCreate` for a table with timestamps: inserts the row when no row has the key.
async fn first_or_create(table: &str, key: (&str, &str), attributes: Values) -> laravel::Result<()> {
    if db::table(table).filter(col(key.0).eq(key.1)).exists().await? {
        return Ok(());
    }

    let now = now();
    db::table(table)
        .insert(
            attributes
                .set(key.0, key.1)
                .set("updated_at", now.as_str())
                .set("created_at", now.as_str()),
        )
        .await?;

    Ok(())
}

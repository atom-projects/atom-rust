use laravel::db::{self, Values, col, seeder, values};
use laravel::hash::Password;
use laravel::model::create;
use laravel::str;

use crate::actions::passwords;
use crate::models::User;

const ADMIN_LOOK: &str =
    "fa-201407-1324.hr-828-1035.ch-3001-1261-1408.sh-3068-92-1408.cp-9032-1308.lg-270-1281.hd-209-3";

#[seeder]
pub async fn website_languages() -> laravel::Result<()> {
    let rows: Vec<Values> = LANGUAGES
        .iter()
        .map(|(country_code, language)| values! { country_code: *country_code, language: *language })
        .collect();
    db::table("website_languages")
        .upsert(rows, ["country_code"], ["country_code", "language"])
        .await?;

    Ok(())
}

#[seeder]
pub async fn website_wordfilter() -> laravel::Result<()> {
    let now = super::now();
    let rows: Vec<Values> = WORDS
        .iter()
        .map(|word| values! { created_at: now.as_str(), updated_at: now.as_str(), word: *word })
        .collect();
    db::table("website_wordfilter")
        .upsert(rows, ["word"], ["word", "created_at", "updated_at"])
        .await?;

    Ok(())
}

#[seeder]
pub async fn website_teams() -> laravel::Result<()> {
    let now = super::now();
    let rows: Vec<Values> = TEAMS
        .iter()
        .map(|rank_name| values! { created_at: now.as_str(), rank_name: *rank_name, updated_at: now.as_str() })
        .collect();
    db::table("website_teams")
        .upsert(rows, ["rank_name"], ["rank_name", "updated_at"])
        .await?;

    Ok(())
}

#[seeder]
pub async fn website_rare_values_categories() -> laravel::Result<()> {
    let now = super::now();
    let rows: Vec<Values> = RARE_VALUE_CATEGORIES
        .iter()
        .zip(1..)
        .map(|(name, priority): (&&str, i32)| {
            values! { badge: "hotel-icon", created_at: now.as_str(), name: *name, priority: priority, updated_at: now.as_str() }
        })
        .collect();
    db::table("website_rare_value_categories")
        .upsert(rows, ["name"], ["name", "badge", "priority", "updated_at"])
        .await?;

    Ok(())
}

/// The task belongs to a player with the emulator's top rank, or to a new `Admin` player when there is none.
#[seeder]
pub async fn website_maintenance_tasks() -> laravel::Result<()> {
    let highest_rank = super::highest_rank().await?;
    let owner: Option<i32> = db::query!(
        "SELECT id FROM users WHERE COALESCE((SELECT MAX(roles.security_level) FROM user_roles \
         INNER JOIN roles ON roles.id = user_roles.role_id WHERE user_roles.user_id = users.id \
         AND (user_roles.expires_at IS NULL OR user_roles.expires_at > UTC_TIMESTAMP(6))), 1) = {highest_rank} \
         ORDER BY id LIMIT 1"
    )
    .scalar()
    .await?;
    let owner = match owner {
        Some(owner) => owner,
        None => create_admin(highest_rank).await?,
    };

    super::first_or_create(
        "website_maintenance_tasks",
        ("task", "Working on the hotel"),
        Values::new().set("user_id", owner).set("completed", false),
    )
    .await
}

/// PHP creates a factory player when there is none. A fresh install always has the `Admin` player here.
#[seeder]
pub async fn website_articles() -> laravel::Result<()> {
    let author: Option<i32> = db::table("users").order_by("id").value("id").await?;
    let author = match author {
        Some(author) => author,
        None => create_admin(super::highest_rank().await?).await?,
    };
    let hotel_name: Option<String> = db::table("website_settings")
        .filter(col("key").eq("hotel_name"))
        .value("value")
        .await?;

    super::first_or_create(
        "website_articles",
        ("slug", "atom-cms-has-been-installed"),
        Values::new()
            .set("image", "website_news_images/default.png")
            .set("title", "Atom CMS has been installed")
            .set(
                "short_story",
                "Atom CMS is installed and your hotel is ready. Here are your first steps.",
            )
            .set(
                "full_story",
                STORY.replace("{hotel}", &super::escape(hotel_name.as_deref().unwrap_or_default())),
            )
            .set("user_id", author),
    )
    .await
}

/// The installer's `Admin` player, with an unknown random password and the PlusEMU rows that every player has.
async fn create_admin(rank: i64) -> laravel::Result<i32> {
    let now = laravel::now();
    let password = passwords::make(&Password::from(str::password(32))).await?;
    let admin = create!(User {
        username: "Admin",
        password: password,
        mail: "admin@example.com",
        motto: "Atom",
        look: ADMIN_LOOK,
        credits: 0,
        ip_reg: "127.0.0.1",
        ip_last: "127.0.0.1",
        account_created: now.datetime(),
        last_login: u32::try_from(now.timestamp().as_second()).unwrap_or_default(),
    })
    .await?;

    let logged_at = super::now();
    let changes = serde_json::json!({
        "attributes": { "id": admin.id, "username": "Admin", "motto": "Atom", "rank": 1, "credits": 0 }
    });
    db::table("activity_log")
        .insert(values! {
            log_name: "default",
            attribute_changes: changes.to_string(),
            properties: "[]",
            event: "created",
            subject_id: admin.id,
            subject_type: "App\\Models\\User",
            description: "created",
            updated_at: logged_at.as_str(),
            created_at: logged_at.as_str(),
        })
        .await?;

    let level = rank.clamp(1, 7);
    let role: Option<i32> = db::query!(
        "SELECT id FROM roles WHERE security_level = {level} \
         ORDER BY CASE WHEN {level} = 1 AND slug IN ('user', 'default', 'member') THEN 0 ELSE 1 END, \
         CASE WHEN {level} > 1 THEN weight ELSE 0 END DESC, id LIMIT 1"
    )
    .scalar()
    .await?;
    let role = role.ok_or_else(|| laravel::Error::msg(format!("PlusEMU has no role for security level {level}.")))?;
    db::table("user_roles")
        .insert_or_ignore(values! { user_id: admin.id, role_id: role, created_at: logged_at.as_str() })
        .await?;
    db::table("users")
        .filter(col("id").eq(admin.id))
        .update(values! { rank: level })
        .await?;
    db::table("users_settings")
        .insert_or_ignore(values! { user_id: admin.id, home_room: 0 })
        .await?;
    db::table("user_statistics")
        .insert_or_ignore(values! { id: admin.id })
        .await?;

    Ok(admin.id)
}

const LANGUAGES: [(&str, &str); 12] = [
    ("en", "English"),
    ("da", "Danish"),
    ("fi", "Finnish"),
    ("de", "German"),
    ("fr", "French"),
    ("tr", "Turkish"),
    ("se", "Swedish"),
    ("nl", "Netherland"),
    ("br", "Portuguese (Brazil)"),
    ("it", "Italy"),
    ("es", "Spain"),
    ("no", "Norwegian"),
];

const WORDS: [&str; 12] = [
    "fuck", "idiot", "hotel", "nigger", "nigga", "retard", "faggot", "tranny", "bitch", "cunt", "cock", "pussy",
];

const TEAMS: [&str; 3] = ["DJ", "Wired Expert", "Event planner"];

const RARE_VALUE_CATEGORIES: [&str; 4] = ["Limited Edition", "Ultra rares", "Super rares", "Regulars"];

const STORY: &str = "<p><strong>Welcome to {hotel}!</strong> Atom CMS is installed and your website works. Thank you for choosing Atom CMS.</p>\n<p>We posted this article so your news page is not empty. When you post your own news, you can edit or delete it in Housekeeping.</p>\n<h3>Your first steps</h3>\n<ol>\n<li>Log in with your staff account and open <a href=\"/housekeeping\">Housekeeping</a>. There you manage your settings, users, news, shop and more.</li>\n<li>Choose a theme and the languages your players can use. Read <a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/3.-Theme-system.md\">Theme system</a> and <a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/2.-Language-%26-translations.md\">Language and translations</a>.</li>\n<li>Connect your game client. Read <a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/8.-Nitro-setup.md\">Nitro, Flash and AIR clients</a>.</li>\n<li>If you want to sell items, set up the shop. Read <a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/9.-Shop-setup.md\">Shop and PayPal</a>.</li>\n</ol>\n<h3>Protect your hotel</h3>\n<ul>\n<li><a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/4.-Bot-protection.md\">Bot protection</a> stops bots from creating accounts.</li>\n<li><a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/5.-VPN-Prevention.md\">VPN and IP restrictions</a> block VPNs and the IP addresses you choose.</li>\n<li><a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/Two%E2%80%90factor-authentication.md\">Two-factor authentication</a> asks for a code from an app when someone logs in.</li>\n</ul>\n<h3>Need help?</h3>\n<p>Every guide is in the <a href=\"https://github.com/atom-projects/atom-cms/blob/main/docs/wiki/README.md\">Atom CMS documentation</a>. If you still have a question, ask in our <a href=\"https://discord.gg/pP6HyZedAj\">Discord</a>.</p>\n<p>Good luck with your hotel!</p>";

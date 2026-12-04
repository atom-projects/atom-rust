use laravel::db::{Values, seeder};

use crate::support::permissions;

const STAFF_RANK: i64 = 6;
const SENSITIVE_PERMISSION: &str = "manage_sensitive_website_settings";
const SENSITIVE_PERMISSION_SKIPPED: &str = "Atom could not read the top rank from the emulator, so it did not create the manage_sensitive_website_settings permission. Until you add it, nobody can change the client, file path, RCON, housekeeping link and staff two-factor settings. When Atom can read the emulator ranks, run db:seed housekeeping_permissions to add it for your top rank.";

#[seeder]
pub async fn website_permissions() -> laravel::Result<()> {
    add(&WEBSITE_PERMISSIONS, "website_permissions").await
}

#[seeder]
pub async fn housekeeping_permissions() -> laravel::Result<()> {
    add(&HOUSEKEEPING_PERMISSIONS, "website_housekeeping_permissions").await?;

    let Some(top_rank) = top_rank().await? else {
        tracing::warn!("{SENSITIVE_PERMISSION_SKIPPED}");
        eprintln!("{SENSITIVE_PERMISSION_SKIPPED}");
        return Ok(());
    };
    super::first_or_create(
        "website_housekeeping_permissions",
        ("permission", SENSITIVE_PERMISSION),
        Values::new().set("min_rank", top_rank).set(
            "description",
            "The minimum rank required before being able to change the client, file path, RCON and staff two-factor website settings",
        ),
    )
    .await?;

    permissions::forget().await
}

/// A permission's rank never passes the emulator's top rank, so a hotel with fewer ranks can still use it.
async fn add(list: &[(&str, i64, &str)], table: &str) -> laravel::Result<()> {
    let ceiling = top_rank().await?.unwrap_or(STAFF_RANK);

    for (permission, min_rank, description) in list {
        super::first_or_create(
            table,
            ("permission", permission),
            Values::new()
                .set("min_rank", (*min_rank).min(ceiling))
                .set("description", *description),
        )
        .await?;
    }

    permissions::forget().await
}

/// The top PlusEMU role level, never below the staff rank. None without roles.
async fn top_rank() -> laravel::Result<Option<i64>> {
    let highest = super::highest_rank().await?;

    Ok((highest > 0).then(|| highest.max(STAFF_RANK)))
}

const WEBSITE_PERMISSIONS: [(&str, i64, &str); 7] = [
    ("bypass_vpn", 6, "Min rank to bypass vpn blocker check"),
    ("housekeeping_access", 7, "Minimum required rank to access housekeeping"),
    (
        "delete_article_comments",
        7,
        "Minimum required rank to delete article comments without being the author",
    ),
    (
        "manage_website_tickets",
        7,
        "Minimum required rank to view and reply to others tickets",
    ),
    (
        "delete_website_tickets",
        7,
        "Minimum required rank to delete others tickets",
    ),
    (
        "delete_website_ticket_replies",
        7,
        "Minimum required rank to delete replies on a ticket",
    ),
    ("generate_logo", 7, "Minimum required rank to use the logo generator"),
];

const HOUSEKEEPING_PERMISSIONS: [(&str, i64, &str); 33] = [
    (
        "can_access_housekeeping",
        6,
        "The minimum rank required before being able to login to the housekeeping",
    ),
    (
        "edit_user",
        6,
        "The minimum rank required before being able to edit a user",
    ),
    (
        "reset_user_password",
        6,
        "The minimum rank required before being able to reset the password for a user",
    ),
    (
        "delete_user",
        7,
        "The minimum rank required before being able to delete a user",
    ),
    (
        "write_article",
        6,
        "The minimum rank required before being able to write an article",
    ),
    (
        "edit_article",
        6,
        "The minimum rank required before being able to edit an article",
    ),
    (
        "delete_article",
        6,
        "The minimum rank required before being able to delete an article",
    ),
    (
        "manage_wordfilter",
        6,
        "The minimum rank required before being able to manage the wordfilter",
    ),
    (
        "manage_bans",
        6,
        "The minimum rank required before being able to manage the bans",
    ),
    (
        "manage_room_chatlogs",
        6,
        "The minimum rank required before being able to read room chatlogs",
    ),
    (
        "manage_private_chatlogs",
        6,
        "The minimum rank required before being able to read private chatlogs",
    ),
    (
        "manage_catalog_pages",
        6,
        "The minimum rank required before being able to manage catalog pages",
    ),
    (
        "delete_catalog_pages",
        6,
        "The minimum rank required before being able to delete catalog pages",
    ),
    (
        "manage_emulator_settings",
        6,
        "The minimum rank required before being able to manage emulator settings",
    ),
    (
        "manage_emulator_texts",
        6,
        "The minimum rank required before being able to manage emulator texts",
    ),
    (
        "manage_website_settings",
        6,
        "The minimum rank required before being able to manage website settings",
    ),
    (
        "manage_website_blacklists",
        6,
        "The minimum rank required before being able to manage website blacklists",
    ),
    (
        "manage_website_whitelists",
        6,
        "The minimum rank required before being able to manage website whitelists",
    ),
    (
        "view_activity_logs",
        7,
        "The minimum rank required before being able to view activity logs",
    ),
    (
        "manage_staff_applications",
        7,
        "The minimum rank required before being able to manage staff applications",
    ),
    (
        "delete_website_settings",
        7,
        "The minimum rank required before being able to delete website settings",
    ),
    (
        "manage_permissions",
        7,
        "The minimum rank required before being able to manage hotel rank permissions",
    ),
    (
        "delete_permissions",
        7,
        "The minimum rank required before being able to delete hotel rank permissions",
    ),
    (
        "manage_article_tags",
        6,
        "The minimum rank required before being able to manage article tags",
    ),
    (
        "manage_teams",
        6,
        "The minimum rank required before being able to manage teams",
    ),
    (
        "manage_achievements",
        7,
        "The minimum rank required before being able to manage achievements",
    ),
    (
        "manage_commandlogs",
        7,
        "The minimum rank required before being able to manage command logs",
    ),
    (
        "manage_camera_web",
        7,
        "The minimum rank required before being able to manage published camera photos",
    ),
    (
        "manage_housekeeping_permissions",
        7,
        "The minimum rank required before being able to manage housekeeping permissions",
    ),
    (
        "manage_home_items",
        7,
        "The minimum rank required before being able to manage user home items and categories",
    ),
    (
        "manage_badges",
        6,
        "The minimum rank required before being able to manage badges, badge uploads and drawn badges",
    ),
    (
        "manage_website_ads",
        6,
        "The minimum rank required before being able to manage website advertisements",
    ),
    (
        "manage_shop",
        7,
        "The minimum rank required before being able to manage shop packages, items and categories",
    ),
];

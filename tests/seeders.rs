use laravel::db::{self, col, values};
use laravel::storage;
use laravel::testing::prelude::*;

fn app_named_habbo() -> Application {
    app::testing::configure().with_env("APP_NAME", "Habbo").create()
}

async fn plus_roles(levels: &[(&str, i32, i32)]) -> laravel::Result<()> {
    for (slug, security_level, weight) in levels {
        db::table("roles")
            .insert(values! { slug: *slug, name: *slug, security_level: *security_level, weight: *weight })
            .await?;
    }

    Ok(())
}

async fn plus_fresh_install_roles() -> laravel::Result<()> {
    plus_roles(&[
        ("default", 1, 0),
        ("moderator", 3, 30),
        ("manager", 6, 60),
        ("developer", 7, 80),
        ("owner", 7, 90),
    ])
    .await
}

async fn role_id(slug: &str) -> laravel::Result<i64> {
    let id: Option<i64> = db::table("roles").filter(col("slug").eq(slug)).value("id").await?;

    Ok(id.unwrap())
}

async fn count(table: &str) -> laravel::Result<u64> {
    db::table(table).count().await
}

const SEEDED_TABLES: [&str; 20] = [
    "website_settings",
    "website_languages",
    "website_permissions",
    "website_wordfilter",
    "website_maintenance_tasks",
    "website_articles",
    "website_teams",
    "website_shop_categories",
    "website_shop_items",
    "website_shop_packages",
    "website_shop_package_items",
    "website_rule_categories",
    "website_rules",
    "website_help_center_categories",
    "website_rare_value_categories",
    "website_housekeeping_permissions",
    "home_categories",
    "home_items",
    "user_home_items",
    "users",
];

#[laravel::test(app = app_named_habbo)]
async fn a_fresh_install_gets_the_default_content(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    plus_fresh_install_roles().await?;

    app.seed(app::seeders::database).await;

    for (table, rows) in [
        ("website_settings", 63),
        ("website_languages", 12),
        ("website_permissions", 7),
        ("website_wordfilter", 12),
        ("website_maintenance_tasks", 1),
        ("website_articles", 1),
        ("website_teams", 3),
        ("website_shop_categories", 8),
        ("website_shop_items", 67),
        ("website_shop_packages", 30),
        ("website_shop_package_items", 105),
        ("website_rule_categories", 3),
        ("website_rules", 25),
        ("website_help_center_categories", 6),
        ("website_rare_value_categories", 4),
        ("website_housekeeping_permissions", 34),
        ("home_categories", 19),
        ("home_items", 571),
        ("user_home_items", 2),
        ("users", 1),
    ] {
        app.assert_database_count(table, rows).await;
    }

    app.assert_database_has("users", json!({ "username": "Admin", "rank": 7, "motto": "Atom" }))
        .await;
    app.assert_database_has("user_roles", json!({ "role_id": role_id("owner").await? }))
        .await;
    app.assert_database_has(
        "website_housekeeping_permissions",
        json!({ "permission": "manage_sensitive_website_settings", "min_rank": 7 }),
    )
    .await;
    app.assert_database_has(
        "website_settings",
        json!({ "key": "start_motto", "value": "I love Habbo hotel" }),
    )
    .await;
    app.assert_database_has("website_help_center_categories", json!({ "name": "Habbo Way" }))
        .await;
    disk.assert_exists("home-items/note-default-note.png").await;

    Ok(())
}

#[laravel::test]
async fn seeding_again_adds_nothing_and_keeps_changes(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    plus_fresh_install_roles().await?;
    app.seed(app::seeders::database).await;
    let mut before = Vec::new();
    for table in SEEDED_TABLES {
        before.push(count(table).await?);
    }
    db::table("website_settings")
        .filter(col("key").eq("theme"))
        .update(values! { value: "atom" })
        .await?;

    app.seed(app::seeders::database).await;

    for (table, rows) in SEEDED_TABLES.into_iter().zip(before) {
        assert_eq!(count(table).await?, rows, "{table}");
    }
    app.assert_database_has("website_settings", json!({ "key": "theme", "value": "atom" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn permission_ranks_never_pass_the_emulator_top_rank(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    plus_roles(&[("default", 1, 0), ("moderator", 4, 40)]).await?;

    app.seed(app::seeders::database).await;

    app.assert_database_has(
        "website_permissions",
        json!({ "permission": "generate_logo", "min_rank": 6 }),
    )
    .await;
    app.assert_database_has(
        "website_housekeeping_permissions",
        json!({ "permission": "delete_user", "min_rank": 6 }),
    )
    .await;
    app.assert_database_has(
        "website_housekeeping_permissions",
        json!({ "permission": "manage_sensitive_website_settings", "min_rank": 6 }),
    )
    .await;
    app.assert_database_has("users", json!({ "username": "Admin", "rank": 4 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn existing_players_get_a_default_home_and_the_top_staff_member_owns_the_maintenance_task(
    app: Application,
) -> laravel::Result<()> {
    storage::fake("public")?;
    plus_fresh_install_roles().await?;
    let owner = app::models::User::factory().ranked(7).create().await?;
    let player = app::models::User::factory().ranked(1).create().await?;

    app.seed(app::seeders::database).await;

    app.assert_database_missing("users", json!({ "username": "Admin" }))
        .await;
    app.assert_database_has("website_maintenance_tasks", json!({ "user_id": owner.id }))
        .await;
    app.assert_database_has("website_articles", json!({ "user_id": owner.id }))
        .await;
    for user in [owner.id, player.id] {
        let homes: u64 = db::table("user_home_items")
            .filter(col("user_id").eq(user))
            .count()
            .await?;
        assert_eq!(homes, 2);
    }

    Ok(())
}

#[laravel::test]
async fn settings_seeding_keeps_only_one_captcha(app: Application) -> laravel::Result<()> {
    for (key, value) in [("google_recaptcha_enabled", "1"), ("cloudflare_turnstile_enabled", "1")] {
        db::table("website_settings")
            .insert(values! { key: key, value: value, comment: "" })
            .await?;
    }

    app.seed(app::seeders::website_settings).await;

    app.assert_database_has(
        "website_settings",
        json!({ "key": "cloudflare_turnstile_enabled", "value": "0" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn settings_seeding_adds_the_vote_site_and_keeps_a_chosen_one(app: Application) -> laravel::Result<()> {
    db::table("website_settings")
        .filter(col("key").eq("vote_site"))
        .delete()
        .await?;

    app.seed(app::seeders::website_settings).await;
    app.assert_database_has("website_settings", json!({ "key": "vote_site", "value": "findretros" }))
        .await;

    db::table("website_settings")
        .filter(col("key").eq("vote_site"))
        .update(values! { value: "habboretros" })
        .await?;
    app.seed(app::seeders::website_settings).await;
    app.assert_database_has(
        "website_settings",
        json!({ "key": "vote_site", "value": "habboretros" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_welcome_article_escapes_the_hotel_name(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    plus_fresh_install_roles().await?;
    db::table("website_settings")
        .insert(values! { key: "hotel_name", value: "Tom & <Jerry>", comment: "" })
        .await?;

    app.seed(app::seeders::database).await;

    let story: Option<String> = db::table("website_articles").value("full_story").await?;
    assert!(story.unwrap().contains("Welcome to Tom &amp; &lt;Jerry&gt;!"));

    Ok(())
}

#[laravel::test]
async fn settings_seeding_moves_the_old_icon_path_to_the_furniture_icon_path(app: Application) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: "rare_values_icons_path", value: "/custom/icons", comment: "" })
        .await?;

    app.seed(app::seeders::website_settings).await;

    app.assert_database_missing("website_settings", json!({ "key": "rare_values_icons_path" }))
        .await;
    app.assert_database_has(
        "website_settings",
        json!({ "key": "furniture_icons_path", "value": "/custom/icons" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn settings_seeding_drops_the_old_icon_path_when_the_furniture_icon_path_exists(
    app: Application,
) -> laravel::Result<()> {
    for (key, value) in [
        ("rare_values_icons_path", "/old/icons"),
        ("furniture_icons_path", "/new/icons"),
    ] {
        db::table("website_settings")
            .insert(values! { key: key, value: value, comment: "" })
            .await?;
    }

    app.seed(app::seeders::website_settings).await;

    app.assert_database_missing("website_settings", json!({ "key": "rare_values_icons_path" }))
        .await;
    app.assert_database_has(
        "website_settings",
        json!({ "key": "furniture_icons_path", "value": "/new/icons" }),
    )
    .await;

    Ok(())
}

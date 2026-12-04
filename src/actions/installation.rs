use laravel::cache;
use laravel::db::{self, col, values};
use laravel::hash::Password;
use laravel::model::update;
use laravel::prelude::*;
use laravel::process::Process;
use laravel::str;
use laravel::task;
use serde::{Deserialize, Serialize};

use crate::actions::passwords;
use crate::config::frontend::Frontend;
use crate::models::{Settings, User};
use crate::support::permissions;

pub const THEMES: [&str; 3] = ["atom", "dusk", "official"];

const BUILD_CACHE_KEY: &str = "installer:theme-build";
const BUILD_OUTPUT_LINES: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildState {
    Idle,
    Manual,
    Building,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeBuild {
    pub theme: Option<String>,
    pub state: BuildState,
    pub output: String,
}

pub async fn is_complete() -> laravel::Result<bool> {
    db::table("website_installation")
        .filter(col("completed").eq(true))
        .exists()
        .await
}

/// The address that entered the setup code first. PHP Atom CMS keeps it in the same row.
pub async fn setup_address() -> laravel::Result<Option<String>> {
    let address: Option<Option<String>> = db::table("website_installation")
        .order_by("id")
        .value("user_ip")
        .await?;

    Ok(address.flatten())
}

/// True when another address has already entered the setup code.
pub async fn claimed_by_another(ip: &str) -> laravel::Result<bool> {
    Ok(setup_address().await?.is_some_and(|address| address != ip))
}

/// The code that unlocks the web installer. PHP Atom CMS keeps it in the same row.
pub async fn setup_code() -> laravel::Result<String> {
    let code: Option<Option<String>> = db::table("website_installation")
        .order_by("id")
        .value("installation_key")
        .await?;

    match code.flatten() {
        Some(code) => Ok(code),
        None => new_setup_code().await,
    }
}

/// Replaces the setup code, so an installer left open in another browser stops working.
pub async fn new_setup_code() -> laravel::Result<String> {
    let code = str::random(32);
    let now = laravel::now().datetime();
    let id: Option<u64> = db::table("website_installation").order_by("id").value("id").await?;

    match id {
        Some(id) => {
            db::table("website_installation")
                .filter(col("id").eq(id))
                .update(values! { installation_key: code.as_str(), user_ip: None::<String>, updated_at: now })
                .await?;
        }
        None => {
            db::table("website_installation")
                .insert(values! {
                    step: 0,
                    completed: false,
                    installation_key: code.as_str(),
                    created_at: now,
                    updated_at: now,
                })
                .await?;
        }
    }

    Ok(code)
}

pub async fn complete() -> laravel::Result<()> {
    setup_code().await?;
    db::table("website_installation")
        .update(values! { completed: true, updated_at: laravel::now().datetime() })
        .await?;
    Settings::forget().await?;
    permissions::forget().await
}

/// Only one build may run, because two builds in the same Nuxt folder break each other.
pub async fn save_theme(theme: &str) -> laravel::Result<ThemeBuild> {
    if theme_build().await?.state == BuildState::Building {
        laravel::abort!(409, "A theme build is already running. Wait until it ends.");
    }

    db::table("website_settings")
        .filter(col("key").eq("theme"))
        .update(values! { value: theme })
        .await?;
    Settings::forget().await?;

    if build_command().is_none() {
        return store_build(Some(theme), BuildState::Manual, String::new()).await;
    }

    let build = store_build(Some(theme), BuildState::Building, String::new()).await?;
    let theme = theme.to_owned();
    task::background(async move { rebuild_theme(&theme).await })?;

    Ok(build)
}

/// Builds the Nuxt site for the theme with the owner's `THEME_BUILD_COMMAND`, which gets the theme as `ATOM_THEME`.
pub async fn rebuild_theme(theme: &str) -> laravel::Result<()> {
    let Some(command) = build_command() else {
        store_build(Some(theme), BuildState::Manual, String::new()).await?;

        return Ok(());
    };

    let result = Process::shell(command)
        .env("ATOM_THEME", theme)
        .timeout(30.minutes())
        .run()
        .await;

    let (state, output) = match result {
        Ok(result) if result.successful() => (BuildState::Succeeded, result.output().into_owned()),
        Ok(result) => (
            BuildState::Failed,
            format!("{}{}", result.output(), result.error_output()),
        ),
        Err(error) => (BuildState::Failed, error.to_string()),
    };
    store_build(Some(theme), state, last_lines(&output)).await?;

    Ok(())
}

pub async fn theme_build() -> laravel::Result<ThemeBuild> {
    Ok(cache::get(BUILD_CACHE_KEY).await?.unwrap_or(ThemeBuild {
        theme: None,
        state: BuildState::Idle,
        output: String::new(),
    }))
}

pub fn rebuilds() -> bool {
    build_command().is_some()
}

fn build_command() -> Option<String> {
    laravel::config()
        .section::<Frontend>()
        .build_command
        .clone()
        .filter(|command| !command.trim().is_empty())
}

async fn store_build(theme: Option<&str>, state: BuildState, output: String) -> laravel::Result<ThemeBuild> {
    let build = ThemeBuild {
        theme: theme.map(str::to_owned),
        state,
        output,
    };
    // A server restart ends a running build, so a stale "building" state must expire soon after the build timeout.
    let lifetime = if state == BuildState::Building {
        35.minutes()
    } else {
        1.day()
    };
    cache::put(BUILD_CACHE_KEY, &build, lifetime).await?;

    Ok(build)
}

fn last_lines(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    let start = lines.len().saturating_sub(BUILD_OUTPUT_LINES);
    let mut tail = lines[start..].join("\n");
    if output.ends_with('\n') && !tail.is_empty() {
        tail.push('\n');
    }

    tail
}

pub struct Owner {
    pub username: String,
    pub claimable: bool,
}

/// The seeded `Admin` player, which the owner turns into their own account, or else the top staff member.
pub async fn owner() -> laravel::Result<Option<Owner>> {
    if let Some(admin) = seeded_admin().await? {
        return Ok(Some(Owner {
            username: admin.username,
            claimable: true,
        }));
    }

    let username: Option<String> = db::query!(
        "SELECT u.username FROM users u
            JOIN user_roles ur ON ur.user_id = u.id
            JOIN roles r ON r.id = ur.role_id
            ORDER BY r.security_level DESC, u.id LIMIT 1"
    )
    .scalar()
    .await?;

    Ok(username.map(|username| Owner {
        username,
        claimable: false,
    }))
}

pub async fn seeded_admin() -> laravel::Result<Option<User>> {
    User::first_where(User::username.eq("Admin")).await
}

pub async fn claim_owner(mut admin: User, username: &str, mail: &str, password: &Password) -> laravel::Result<()> {
    let password = passwords::make(password).await?;
    update!(admin {
        username: username,
        mail: mail,
        password: password,
    })
    .await?;

    Ok(())
}

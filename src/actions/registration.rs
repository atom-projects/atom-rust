use laravel::db::{self, col, values};
use laravel::hash::{Password, PasswordHash};
use laravel::model::{create, update};
use laravel::str;
use laravel::validation::invalid;
use sha2::{Digest, Sha256};

use crate::actions::passwords;
use crate::jobs::SendRegisteredUserWebhook;
use crate::models::{Settings, User};
use crate::support::currencies::{self, Currency};
use crate::support::php_values;

const DEFAULT_MOTTO: &str = "Welcome to the hotel!";
const DEFAULT_LOOK: &str = "hr-100-61.hd-180-1.ch-210-66.lg-270-110.sh-305-62";
const MOTTO_LENGTH: usize = 50;
const LOOK_LENGTH: usize = 255;
const STARTING_BALANCES: [(Currency, &str); 3] = [
    (Currency::Duckets, "start_duckets"),
    (Currency::Diamonds, "start_diamonds"),
    (Currency::Points, "start_points"),
];

pub struct NewPlayer<'a> {
    pub username: &'a str,
    pub mail: &'a str,
    pub password: &'a Password,
    pub beta_code: Option<&'a str>,
    pub referral_code: Option<&'a str>,
    pub ip: &'a str,
}

/// Creates a Plus player the way PHP `CreateNewUser` and its model observers do.
pub async fn register(player: NewPlayer<'_>) -> laravel::Result<User> {
    let password = passwords::make(player.password).await?;
    let locks = lock_keys(&player);

    let user = db::transaction_with_attempts(3, async |_| {
        lock(&locks).await?;

        let settings = Settings::load().await?;
        ensure_allowed(&settings, player.ip).await?;
        ensure_identity_is_available(&player).await?;

        let user = create_player(&settings, &player, &password).await?;
        apply_beta_code(&settings, player.beta_code, &user).await?;
        record_referral(player.referral_code, &user, player.ip).await?;

        db::table("website_registration_locks")
            .filter(col("lock_key").is_in(locks.clone()))
            .delete()
            .await?;

        Ok(user)
    })
    .await?;

    if Settings::load().await?.get("enable_discord_webhook") == Some("1") {
        SendRegisteredUserWebhook {
            username: user.username.clone(),
            ip: player.ip.to_owned(),
            email: player.mail.to_owned(),
        }
        .dispatch()
        .await?;
    }

    Ok(user)
}

pub async fn ensure_open(settings: &Settings) -> laravel::Result<()> {
    if settings.get("disable_registration") == Some("1") {
        invalid!(registration => "Registration is disabled.");
    }

    Ok(())
}

fn lock_keys(player: &NewPlayer<'_>) -> Vec<String> {
    let mut keys: Vec<String> = [
        format!("ip:{}", player.ip),
        format!("mail:{}", player.mail.to_lowercase()),
        format!("username:{}", player.username.to_lowercase()),
    ]
    .iter()
    .map(|identifier| hex::encode(Sha256::digest(identifier.as_bytes())))
    .collect();

    keys.sort();
    keys.dedup();
    keys
}

async fn lock(keys: &[String]) -> laravel::Result<()> {
    for key in keys {
        db::table("website_registration_locks")
            .insert_or_ignore(values! { lock_key: key })
            .await?;
    }

    for key in keys {
        let _: Option<String> = db::table("website_registration_locks")
            .filter(col("lock_key").eq(key))
            .lock_for_update()
            .value("lock_key")
            .await?;
    }

    Ok(())
}

async fn ensure_allowed(settings: &Settings, ip: &str) -> laravel::Result<()> {
    ensure_open(settings).await?;

    let accounts = User::query()
        .filter(User::ip_last.eq(ip) | User::ip_reg.eq(ip))
        .count()
        .await?;
    let allowed = php_values::int(Some(php_values::or(settings.get("max_accounts_per_ip"), "99")));

    if i64::try_from(accounts).unwrap_or(i64::MAX) >= allowed {
        invalid!(registration => "You have reached the max amount of allowed account");
    }

    Ok(())
}

async fn ensure_identity_is_available(player: &NewPlayer<'_>) -> laravel::Result<()> {
    if User::query()
        .filter(User::username.eq(player.username))
        .exists()
        .await?
    {
        invalid!(username => "The username has already been taken.");
    }

    if User::query().filter(User::mail.eq(player.mail)).exists().await? {
        invalid!(mail => "The mail has already been taken.");
    }

    Ok(())
}

async fn create_player(settings: &Settings, player: &NewPlayer<'_>, password: &PasswordHash) -> laravel::Result<User> {
    let motto: String = php_values::or(settings.get("start_motto"), DEFAULT_MOTTO)
        .chars()
        .take(MOTTO_LENGTH)
        .collect();
    let look: String = php_values::or(settings.get("start_look"), DEFAULT_LOOK)
        .chars()
        .take(LOOK_LENGTH)
        .collect();
    let credits = i32::try_from(php_values::int(Some(php_values::or(
        settings.get("start_credits"),
        "1000",
    ))))
    .unwrap_or(i32::MAX);
    let now = laravel::now();

    let mut user = create!(User {
        username: player.username,
        password: password,
        mail: player.mail,
        motto: motto,
        look: look,
        credits: credits,
        ip_reg: player.ip,
        ip_last: player.ip,
        account_created: now.datetime(),
        last_login: u32::try_from(now.timestamp().as_second()).unwrap_or_default(),
    })
    .await?;

    let referral_code = format!("{}{}", user.id, str::random(8));
    update!(user {
        referral_code: Some(referral_code)
    })
    .await?;

    give_plus_role(&user).await?;
    create_plus_settings(settings, &user).await?;
    grant_starting_balances(settings, &user).await?;
    create_default_home(&user).await?;

    Ok(user)
}

async fn give_plus_role(user: &User) -> laravel::Result<()> {
    let role: Option<i32> = db::query!(
        "SELECT id FROM roles WHERE security_level = 1
            ORDER BY CASE WHEN slug IN ('user', 'default', 'member') THEN 0 ELSE 1 END, id LIMIT 1"
    )
    .scalar()
    .await?;
    let role = role.ok_or_else(|| laravel::Error::msg("PlusEMU has no role for security level 1."))?;

    db::table("user_roles")
        .insert_or_ignore(values! {
            user_id: user.id,
            role_id: role,
            created_at: laravel::now().datetime(),
        })
        .await?;
    db::table("users")
        .filter(col("id").eq(user.id))
        .update(values! { rank: 1 })
        .await?;

    Ok(())
}

/// A home room that no longer exists falls back to none, because `users_settings` references `rooms`.
async fn create_plus_settings(settings: &Settings, user: &User) -> laravel::Result<()> {
    let mut home_room = php_values::int(Some(php_values::or(settings.get("hotel_home_room"), "0")));
    if home_room != 0 && !db::table("rooms").filter(col("id").eq(home_room)).exists().await? {
        home_room = 0;
    }

    db::table("users_settings")
        .insert_or_ignore(values! { user_id: user.id, home_room: home_room })
        .await?;
    db::table("user_statistics")
        .insert_or_ignore(values! { id: user.id })
        .await?;

    Ok(())
}

/// PHP grants no starting balances to a player named exactly `Admin`, the installer's account.
async fn grant_starting_balances(settings: &Settings, user: &User) -> laravel::Result<()> {
    if user.username == "Admin" {
        return Ok(());
    }

    for (currency, key) in STARTING_BALANCES {
        let amount = i32::try_from(php_values::int(settings.get(key))).unwrap_or_default();

        if amount > 0 {
            currencies::give(user, currency, amount).await?;
        }
    }

    Ok(())
}

async fn create_default_home(user: &User) -> laravel::Result<()> {
    let background: Option<u64> = db::table("home_items")
        .filter(col("type").eq("b"))
        .order_by("id")
        .value("id")
        .await?;
    let widget: Option<u64> = db::table("home_items")
        .filter(col("type").eq("w") & col("name").eq("My Profile"))
        .order_by("id")
        .value("id")
        .await?;
    let now = laravel::now().timestamp();

    if let Some(background) = background {
        db::table("user_home_items")
            .insert(values! {
                user_id: user.id, home_item_id: background, x: 0, y: 0, z: 0, placed: true,
                theme: None::<String>, created_at: now, updated_at: now,
            })
            .await?;
    }

    if let Some(widget) = widget {
        db::table("user_home_items")
            .insert(values! {
                user_id: user.id, home_item_id: widget, x: 300, y: 100, z: 1, placed: true,
                theme: "default", created_at: now, updated_at: now,
            })
            .await?;
    }

    Ok(())
}

async fn apply_beta_code(settings: &Settings, beta_code: Option<&str>, user: &User) -> laravel::Result<()> {
    let Some(beta_code) = beta_code.filter(|_| settings.get("requires_beta_code") == Some("1")) else {
        return Ok(());
    };

    let claimed = db::table("website_beta_codes")
        .filter(col("code").eq(beta_code) & col("user_id").is_null())
        .update(values! { user_id: user.id, updated_at: laravel::now().timestamp() })
        .await?;

    if claimed != 1 {
        invalid!(beta_code => "The beta code is invalid.");
    }

    Ok(())
}

/// A referral from an unknown code or from the referrer's own IP is ignored and never stops the registration.
async fn record_referral(referral_code: Option<&str>, user: &User, ip: &str) -> laravel::Result<()> {
    let Some(referral_code) = referral_code else {
        return Ok(());
    };
    let referrer = User::query()
        .filter(User::referral_code.eq(referral_code))
        .lock_for_update()
        .first()
        .await?;
    let Some(referrer) =
        referrer.filter(|referrer| referrer.ip_last.as_deref() != Some(ip) && referrer.ip_reg.as_deref() != Some(ip))
    else {
        return Ok(());
    };
    let now = laravel::now().timestamp();

    let counter: Option<u64> = db::table("user_referrals")
        .filter(col("user_id").eq(referrer.id))
        .order_by("id")
        .value("id")
        .await?;
    match counter {
        Some(id) => {
            db::table("user_referrals")
                .filter(col("id").eq(id))
                .update(values! { referrals_total: col("referrals_total") + 1, updated_at: now })
                .await?;
        }
        None => {
            db::table("user_referrals")
                .insert(values! { user_id: referrer.id, referrals_total: 1, created_at: now, updated_at: now })
                .await?;
        }
    }

    db::table("referrals")
        .insert(values! {
            user_id: referrer.id,
            referred_user_id: user.id,
            referred_user_ip: ip,
            created_at: now,
            updated_at: now,
        })
        .await?;

    Ok(())
}

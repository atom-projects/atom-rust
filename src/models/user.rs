use laravel::auth::{Authenticatable, RememberToken};
use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::time::civil::DateTime;
use serde::Deserialize;
use serde::Serialize;

use crate::models::Role;

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i32,
    #[auth(username)]
    pub username: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    #[column("website_remember_token")]
    pub remember_token: Option<RememberToken>,
    #[serde(skip)]
    pub two_factor_secret: Option<String>,
    #[serde(skip)]
    pub two_factor_recovery_codes: Option<String>,
    #[serde(skip)]
    pub two_factor_confirmed_at: Option<Timestamp>,
    #[default]
    pub mail: Option<String>,
    #[default]
    pub rank: Option<u32>,
    #[default]
    pub credits: Option<i32>,
    pub look: Option<String>,
    #[default]
    pub gender: Option<String>,
    pub motto: Option<String>,
    #[default]
    pub online: Option<bool>,
    #[default]
    #[serde(skip)]
    #[default]
    pub ip_last: Option<String>,
    #[serde(skip)]
    pub ip_reg: Option<String>,
    #[serde(skip)]
    pub auth_ticket: Option<String>,
    pub account_created: Option<DateTime>,
    pub last_online: Option<DateTime>,
    #[default]
    pub last_login: u32,
    pub referral_code: Option<String>,
    #[default]
    pub website_balance: u64,
    #[default]
    pub hidden_staff: bool,
    pub team_id: Option<u64>,
}

impl User {
    pub fn has_two_factor(&self) -> bool {
        self.two_factor_secret.is_some() && self.two_factor_confirmed_at.is_some()
    }

    pub async fn current_rank(&self) -> laravel::Result<u32> {
        Self::rank_of(self.id).await
    }

    pub async fn rank_of(user_id: i32) -> laravel::Result<u32> {
        let level = db::query!(
            "SELECT MAX(roles.security_level) FROM user_roles \
             INNER JOIN roles ON roles.id = user_roles.role_id \
             WHERE user_roles.user_id = {user_id} \
             AND (user_roles.expires_at IS NULL OR user_roles.expires_at > UTC_TIMESTAMP(6))"
        )
        .scalar::<Option<u8>>()
        .await?
        .flatten();

        Ok(level.map_or(1, u32::from))
    }

    /// Up to `limit` players in the hotel, in random order. It shuffles only the IDs, which the
    /// `online` index holds, and then loads the chosen rows.
    pub async fn random_online(limit: u64) -> laravel::Result<Vec<User>> {
        let ids = User::query()
            .filter(User::online.eq(true))
            .order_by(db::random())
            .limit(limit)
            .pluck(User::id)
            .await?;
        let mut users = User::query().filter(User::id.is_in(&ids)).get().await?;
        users.sort_by_key(|user| ids.iter().position(|id| *id == user.id));

        Ok(users)
    }
}

#[derive(Deserialize, Serialize)]
pub struct PublicUser {
    pub id: i32,
    pub username: String,
    pub motto: String,
    pub look: String,
    pub online: bool,
}

impl From<&User> for PublicUser {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            username: user.username.clone(),
            motto: user.motto.clone().unwrap_or_default(),
            look: user.look.clone().unwrap_or_default(),
            online: user.online.unwrap_or_default(),
        }
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            username: fake.unique().user_name(),
            password: "password",
            mail: fake.unique().email(),
            look: "hr-100.hd-180-1.ch-210-66.lg-270-82.sh-290-91",
            motto: "I love Atom hotel",
        })
    }

    pub fn two_factor(self, encrypted_secret: impl Into<String>, encrypted_recovery_codes: impl Into<String>) -> Self {
        let (secret, recovery_codes) = (encrypted_secret.into(), encrypted_recovery_codes.into());

        self.state(move |user, _| {
            user.two_factor_secret(&secret)
                .two_factor_recovery_codes(&recovery_codes)
                .two_factor_confirmed_at(laravel::now())
        })
    }

    pub fn ranked(self, security_level: u32) -> Self {
        self.state(move |user, _| user.rank(security_level))
            .after_creating(move |user| async move {
                let role = create!(Role::factory() {
                    security_level: u8::try_from(security_level).unwrap_or(u8::MAX),
                })
                .await?;
                role.users().attach(&user).await?;

                Ok(())
            })
    }

    pub fn online(self) -> Self {
        self.state(|user, _| user.online(true))
    }
}

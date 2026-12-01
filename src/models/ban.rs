use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BanType {
    User,
    Ip,
    Machine,
}

#[model]
pub struct Ban {
    pub id: i32,
    #[default]
    pub bantype: BanType,
    pub value: String,
    pub reason: String,
    pub expire: Option<Timestamp>,
    pub added_by: String,
    pub added_date: Option<Timestamp>,
}

impl Ban {
    pub async fn active_for_ip(ip: &str) -> laravel::Result<Option<Self>> {
        Self::active(BanType::Ip, ip).await
    }

    pub async fn active_for_user(user: &User) -> laravel::Result<Option<Self>> {
        Self::active(BanType::User, &user.username).await
    }

    async fn active(bantype: BanType, value: &str) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(Self::bantype.eq(bantype) & Self::value.eq(value) & Self::expire.gt(laravel::now().timestamp()))
            .order_by(Self::expire.desc())
            .first()
            .await
    }
}

#[factory(Ban)]
pub struct BanFactory;

impl BanFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Ban> {
        create!(Ban {
            bantype: BanType::User,
            value: fake.unique().user_name(),
            reason: "Breaking the hotel rules",
            expire: laravel::now().plus(1.hour()).timestamp(),
            added_by: "System",
        })
    }

    pub fn user(self, user: &User) -> Self {
        let username = user.username.clone();

        self.state(move |ban, _| ban.bantype(BanType::User).value(&username))
    }

    pub fn ip(self, ip: impl Into<String>) -> Self {
        let ip = ip.into();

        self.state(move |ban, _| ban.bantype(BanType::Ip).value(&ip))
    }

    pub fn expired(self) -> Self {
        self.state(|ban, _| ban.expire(laravel::now().minus(1.minute()).timestamp()))
    }
}

use laravel::auth::Authenticated;
use laravel::config::Section;
use laravel::db::{self, col};
use laravel::http::{IntoResponse, NoContent};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, Sometimes, ValidatesRequest};
use serde::Serialize;

use crate::actions::account;
use crate::config::account::Account as AccountConfig;
use crate::http::integration;
use crate::models::{PublicUser, Settings, User};
use crate::rules::{CurrentPassword, UsernameFormat, Wordfilter, with_captcha};
use crate::support::currencies;
use crate::support::{Data, permissions, php_values};

const ONLINE_FRIENDS_SHOWN: u64 = 10;

#[derive(Serialize)]
pub struct Account {
    #[serde(flatten)]
    user: PublicUser,
    mail: Option<String>,
    balances: Balances,
    website_balance: Money,
    can_change_name: bool,
    can_generate_logo: bool,
    can_manage_tickets: bool,
    referral_code: Option<String>,
    referrals_needed: i64,
    referrals_total: i64,
    referral_threshold: i64,
    referral_reward_amount: i64,
    two_factor_enabled: bool,
    online_friends: Vec<OnlineFriend>,
}

#[laravel::input]
pub struct AccountChange {
    #[validate(
        min_length(3),
        max_length(125),
        UsernameFormat,
        unique(User::username, ignore = user),
        Wordfilter
    )]
    username: Sometimes<String>,
    #[validate(required, email, max_length(255), unique(User::mail, ignore = user), Wordfilter)]
    mail: String,
    #[validate(max_length(50), Wordfilter)]
    motto: Option<String>,
}

impl ValidatesRequest for AccountChange {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let rules = with_captcha(rules, request.ip());
        let Some(user) = request.user::<User>().await? else {
            return Ok(rules);
        };

        if user.mail.as_deref() == Some(self.mail.as_str()) {
            return Ok(rules);
        }

        Ok(rules.field(
            "current_password",
            [Rule::required(), Rule::custom(CurrentPassword(user))],
        ))
    }
}

#[derive(Serialize)]
pub struct Balances {
    credits: i64,
    duckets: i64,
    diamonds: i64,
    points: i64,
}

#[derive(Serialize)]
pub struct Money {
    amount_minor: u64,
    currency: String,
}

#[derive(Serialize)]
pub struct OnlineFriend {
    #[serde(flatten)]
    user: PublicUser,
    last_online: i64,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    config: Section<AccountConfig>,
) -> laravel::Result<Json<Data<Account>>> {
    let settings = Settings::load().await?;
    let referrals_total = referrals_total(&user).await?;
    let activity_points = currencies::activity_points(user.id).await?;
    let referral_threshold = php_values::int(Some(settings.get("referrals_needed").unwrap_or("5")));

    Ok(Json(Data::new(Account {
        user: PublicUser::from(&user),
        mail: user.mail.clone(),
        balances: Balances {
            credits: user.credits.map_or(0, i64::from),
            duckets: activity_points.duckets,
            diamonds: activity_points.diamonds,
            points: activity_points.points,
        },
        website_balance: Money {
            amount_minor: user.website_balance,
            currency: config.currency_code(),
        },
        can_change_name: false,
        can_generate_logo: permissions::allows(&user, "generate_logo").await?,
        can_manage_tickets: permissions::allows(&user, "manage_website_tickets").await?,
        referral_code: user.referral_code.clone(),
        referrals_needed: referral_threshold - referrals_total,
        referrals_total,
        referral_threshold,
        referral_reward_amount: php_values::int(settings.get("referral_reward_amount")),
        two_factor_enabled: user.has_two_factor(),
        online_friends: online_friends(&user).await?,
    })))
}

/// Plus has no rename grant, so a different username is always refused, as PHP does on Plus.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(change): Valid<AccountChange>,
) -> laravel::Result<Response> {
    let username = change.username.present().map(String::as_str);

    match account::update(&mut user, change.mail, change.motto, username).await {
        Ok(()) => Ok(NoContent.into_response()),
        Err(error) => integration::rescue(error),
    }
}

async fn referrals_total(user: &User) -> laravel::Result<i64> {
    let total: Option<u64> = db::table("user_referrals")
        .filter(col("user_id").eq(user.id))
        .order_by("id")
        .value("referrals_total")
        .await?;

    Ok(total.map_or(0, |total| i64::try_from(total).unwrap_or(i64::MAX)))
}

async fn online_friends(user: &User) -> laravel::Result<Vec<OnlineFriend>> {
    let friendships: Vec<(i32, i32)> = db::table("messenger_friendships")
        .select(["user_one_id", "user_two_id"])
        .filter(col("user_one_id").eq(user.id) | col("user_two_id").eq(user.id))
        .get()
        .await?;
    let friend_ids: Vec<i32> = friendships
        .into_iter()
        .map(|(one, two)| if one == user.id { two } else { one })
        .collect();
    if friend_ids.is_empty() {
        return Ok(Vec::new());
    }

    let friends = User::query()
        .filter(User::id.is_in(friend_ids) & User::online.eq(true))
        .order_by(User::last_online.desc())
        .limit(ONLINE_FRIENDS_SHOWN)
        .get()
        .await?;

    Ok(friends
        .iter()
        .map(|friend| OnlineFriend {
            user: PublicUser::from(friend),
            last_online: friend
                .last_online
                .and_then(|seen| seen.in_tz("UTC").ok())
                .map_or(0, |seen| seen.timestamp().as_second()),
        })
        .collect())
}

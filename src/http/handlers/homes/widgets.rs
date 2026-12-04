use laravel::auth::Auth;
use laravel::db::{self, col};
use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{HomeItem, PublicUser, User, UserHomeItem, UserHomeMessage, UserHomeRating};
use crate::support::Data;

/// The guestbook is public and has no pages, so it shows only the newest messages.
const GUESTBOOK_MESSAGES: u64 = 50;

#[derive(Serialize)]
pub struct Widget {
    id: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    supported: bool,
    content: Option<WidgetContent>,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum WidgetContent {
    Profile(PublicUser),
    Rooms(Vec<Room>),
    Badges(Page<Badge>),
    Friends(Page<PublicUser>),
    Rating(Rating),
    Guestbook(Vec<GuestbookMessage>),
}

#[derive(Serialize)]
pub struct Page<T> {
    items: Vec<T>,
    current_page: u64,
    last_page: u64,
    total: u64,
}

impl<T> Page<T> {
    fn from_paginator<R>(page: Paginator<R>, map: impl FnMut(R) -> T) -> Self {
        Self {
            current_page: page.current_page(),
            last_page: page.last_page(),
            total: page.total(),
            items: page.into_items().into_iter().map(map).collect(),
        }
    }
}

#[derive(Serialize, db::FromRow)]
pub struct Room {
    id: i32,
    #[db(rename = "caption")]
    name: String,
    description: String,
    state: String,
}

#[derive(db::FromRow)]
pub struct BadgeRow {
    badge_id: String,
    badge_slot: i32,
}

#[derive(Serialize)]
pub struct Badge {
    code: String,
    slot: i32,
}

#[derive(Serialize)]
pub struct Rating {
    average: f64,
    total: u64,
    positive: u64,
}

#[derive(Serialize)]
pub struct GuestbookMessage {
    id: u64,
    content: String,
    created_at: Option<String>,
    author: PublicUser,
}

pub async fn show(auth: Auth<User>, user: User, item: UserHomeItem) -> laravel::Result<Json<Data<Widget>>> {
    let viewer = auth.user().await?;
    let is_owner = viewer.is_some_and(|viewer| viewer.id == user.id);
    laravel::abort_unless(item.placed || is_owner, 404)?;

    let definition = HomeItem::find_or_fail(item.home_item_id).await?;
    let kind = definition.widget_type().or_abort(404)?;

    Ok(Json(Data::new(Widget {
        id: item.id,
        kind,
        supported: kind != "my-groups",
        content: content(kind, &user).await?,
    })))
}

async fn content(kind: &str, user: &User) -> laravel::Result<Option<WidgetContent>> {
    let content = match kind {
        "my-profile" => WidgetContent::Profile(PublicUser::from(user)),
        "my-rooms" => WidgetContent::Rooms(rooms(user).await?),
        "my-badges" => WidgetContent::Badges(badges(user).await?),
        "my-friends" => WidgetContent::Friends(friends(user).await?),
        "my-rating" => WidgetContent::Rating(rating(user).await?),
        "my-guestbook" => WidgetContent::Guestbook(guestbook(user).await?),
        _ => return Ok(None),
    };

    Ok(Some(content))
}

async fn rooms(user: &User) -> laravel::Result<Vec<Room>> {
    db::table("rooms")
        .select(["id", "caption", "description", "state"])
        .filter(col("owner").eq(user.id))
        .order_by("id")
        .get()
        .await
}

async fn badges(user: &User) -> laravel::Result<Page<Badge>> {
    let page = db::table("user_badges")
        .select(["badge_id", "badge_slot"])
        .filter(col("user_id").eq(user.id))
        .order_by(col("id").desc())
        .paginate::<BadgeRow>(16)
        .page_name("badges_page")
        .await?;

    Ok(Page::from_paginator(page, |badge| Badge {
        code: badge.badge_id,
        slot: badge.badge_slot,
    }))
}

async fn friends(user: &User) -> laravel::Result<Page<PublicUser>> {
    let friendships: Vec<(i32, i32)> = db::table("messenger_friendships")
        .select(["user_one_id", "user_two_id"])
        .filter(col("user_one_id").eq(user.id) | col("user_two_id").eq(user.id))
        .get()
        .await?;
    let friend_ids: Vec<i32> = friendships
        .into_iter()
        .map(|(one, two)| if one == user.id { two } else { one })
        .collect();

    let page = User::query()
        .filter(User::id.is_in(friend_ids))
        .order_by(User::username)
        .paginate(8)
        .page_name("friends_page")
        .await?;

    Ok(Page::from_paginator(page, |friend| PublicUser::from(&friend)))
}

async fn rating(user: &User) -> laravel::Result<Rating> {
    let ratings = UserHomeRating::query().filter(UserHomeRating::rated_user_id.eq(user.id));
    let average = ratings.avg(UserHomeRating::rating).await?.unwrap_or_default();

    Ok(Rating {
        average: (average * 10.0).round() / 10.0,
        total: ratings.count().await?,
        positive: ratings.clone().filter(UserHomeRating::rating.ge(4)).count().await?,
    })
}

async fn guestbook(user: &User) -> laravel::Result<Vec<GuestbookMessage>> {
    let messages = UserHomeMessage::query()
        .filter(UserHomeMessage::recipient_user_id.eq(user.id))
        .with(UserHomeMessage::user)
        .order_by(UserHomeMessage::created_at.desc())
        .order_by(UserHomeMessage::id.desc())
        .limit(GUESTBOOK_MESSAGES)
        .get()
        .await?;

    Ok(messages
        .into_iter()
        .map(|message| GuestbookMessage {
            id: message.id,
            created_at: message
                .created_at
                .map(|created_at| created_at.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()),
            author: PublicUser::from(&*message.user),
            content: message.content,
        })
        .collect())
}

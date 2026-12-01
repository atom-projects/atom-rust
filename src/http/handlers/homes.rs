pub mod inventory;
pub mod messages;
pub mod purchases;
pub mod ratings;
pub mod widgets;

use laravel::db;
use laravel::http::NoContent;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::civil;
use laravel::url;
use serde::Serialize;

use crate::actions::homes::strip_tags;
use crate::models::{HomeItem, HomeItemType, HomePolicy, PublicUser, User, UserHomeItem};
use crate::support::Data;

#[derive(Serialize)]
pub struct Home {
    user: PublicUser,
    member_since: String,
    active_background: Option<OwnedItem>,
    items: Vec<OwnedItem>,
}

#[derive(Serialize)]
pub struct OwnedItem {
    id: u64,
    x: i32,
    y: i32,
    z: i32,
    placed: bool,
    is_reversed: bool,
    theme: Option<String>,
    extra_data: Option<String>,
    definition: ItemDefinition,
}

impl From<&UserHomeItem> for OwnedItem {
    fn from(item: &UserHomeItem) -> Self {
        Self {
            id: item.id,
            x: item.x,
            y: item.y,
            z: item.z,
            placed: item.placed,
            is_reversed: item.is_reversed,
            theme: item.theme.clone(),
            extra_data: item.extra_data.clone(),
            definition: ItemDefinition::from(&*item.home_item),
        }
    }
}

#[derive(Serialize)]
pub struct ItemDefinition {
    id: u64,
    category_id: Option<u64>,
    #[serde(rename = "type")]
    kind: HomeItemType,
    name: String,
    image: Option<String>,
    price: i32,
    currency: i32,
    limit: Option<i32>,
    total_bought: i32,
    widget_type: Option<&'static str>,
}

impl From<&HomeItem> for ItemDefinition {
    fn from(item: &HomeItem) -> Self {
        Self {
            id: item.id,
            category_id: item.home_category_id,
            kind: item.kind,
            name: item.name.clone(),
            image: (!item.image.is_empty()).then(|| storage_url(&item.image)),
            price: item.price,
            currency: item.currency_type,
            limit: item.limit,
            total_bought: item.total_bought,
            widget_type: item.widget_type(),
        }
    }
}

pub fn storage_url(path: &str) -> String {
    if path.starts_with('/') || path.starts_with("http") {
        url::to(path)
    } else {
        url::to(&format!("/storage/{path}"))
    }
}

#[laravel::input]
#[validate(authorize(HomePolicy::update, route("user")))]
pub struct SaveHome {
    #[validate(max_items(200))]
    items: Option<Vec<ItemPlacement>>,
    #[serde(rename = "backgroundId")]
    #[validate(required, min_value(0))]
    background_id: i64,
}

#[laravel::input]
pub struct ItemPlacement {
    #[validate(required, min_value(1))]
    id: i64,
    #[validate(required, min_value(0), max_value(2000))]
    x: i32,
    #[validate(required, min_value(0), max_value(2000))]
    y: i32,
    #[validate(required, min_value(0), max_value(1000))]
    z: i32,
    is_reversed: Option<bool>,
    #[validate(max_length(15))]
    theme: Option<String>,
    placed: Option<bool>,
    #[validate(max_length(2000))]
    extra_data: Option<String>,
}

pub async fn show(user: User) -> laravel::Result<Json<Data<Home>>> {
    let (backgrounds, items): (Vec<_>, Vec<_>) = UserHomeItem::query()
        .filter(UserHomeItem::user_id.eq(user.id) & UserHomeItem::placed.eq(true))
        .with(UserHomeItem::home_item)
        .order_by(UserHomeItem::id)
        .get()
        .await?
        .into_iter()
        .partition(|item| item.home_item.kind == HomeItemType::Background);

    Ok(Json(Data::new(Home {
        user: PublicUser::from(&user),
        member_since: member_since(&user),
        active_background: backgrounds.first().map(OwnedItem::from),
        items: items.iter().map(OwnedItem::from).collect(),
    })))
}

pub async fn update(user: User, Valid(home): Valid<SaveHome>) -> laravel::Result<NoContent> {
    change_background(&user, home.background_id).await?;

    if let Some(placements) = home.items.filter(|items| !items.is_empty()) {
        arrange(&user, &placements).await?;
    }

    Ok(NoContent)
}

fn member_since(user: &User) -> String {
    let created = user
        .account_created
        .unwrap_or_else(|| civil::date(1970, 1, 1).at(0, 0, 0, 0));

    created.strftime("%Y-%m-%dT%H:%M:%S+00:00").to_string()
}

async fn change_background(user: &User, background_id: i64) -> laravel::Result<()> {
    let Ok(background_id) = u64::try_from(background_id) else {
        return Ok(());
    };
    let Some(mut background) = UserHomeItem::query()
        .filter(UserHomeItem::id.eq(background_id) & UserHomeItem::user_id.eq(user.id) & UserHomeItem::placed.eq(false))
        .first()
        .await?
    else {
        return Ok(());
    };

    let placed_backgrounds = UserHomeItem::query()
        .filter(UserHomeItem::user_id.eq(user.id) & UserHomeItem::placed.eq(true))
        .has_where(UserHomeItem::home_item, HomeItem::kind.eq(HomeItemType::Background));
    update!(placed_backgrounds { placed: false }).await?;

    update!(background { placed: true }).await?;

    Ok(())
}

async fn arrange(user: &User, placements: &[ItemPlacement]) -> laravel::Result<()> {
    let ids: Vec<u64> = placements
        .iter()
        .filter_map(|placement| u64::try_from(placement.id).ok())
        .collect();
    let items = UserHomeItem::query()
        .filter(UserHomeItem::user_id.eq(user.id) & UserHomeItem::id.is_in(ids))
        .with(UserHomeItem::home_item)
        .get()
        .await?;

    db::transaction(async |_| {
        for mut item in items {
            let Some(placement) = placements
                .iter()
                .find(|placement| u64::try_from(placement.id) == Ok(item.id))
            else {
                continue;
            };

            place(&mut item, placement).await?;
        }

        Ok(())
    })
    .await
}

async fn place(item: &mut UserHomeItem, placement: &ItemPlacement) -> laravel::Result<()> {
    let definition = &item.home_item;
    let placed = placement.placed.unwrap_or(item.placed);
    let theme = placement
        .theme
        .clone()
        .or_else(|| definition.default_theme().map(str::to_owned));
    let mut extra_data = match placement.extra_data.as_deref() {
        Some(text) if !text.is_empty() && text != "0" => Some(strip_tags(text)),
        _ => item.extra_data.clone(),
    };

    if !placed && definition.kind == HomeItemType::Note {
        extra_data = Some(String::new());
    }

    update!(item {
        placed,
        x: placement.x,
        y: placement.y,
        z: placement.z,
        is_reversed: placement.is_reversed.unwrap_or(item.is_reversed),
        theme,
        extra_data,
    })
    .await?;

    Ok(())
}

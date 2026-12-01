use std::collections::{HashMap, HashSet};

use laravel::cache;
use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::url;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{PublicUser, RareValue, RareValueCategory, Settings, User};
use crate::support::{Data, php};

const MAX_HOLDERS: u64 = 100;

#[laravel::query]
pub struct RareValueFilters {
    search: Option<String>,
    category: Option<String>,
}

#[derive(Serialize)]
pub struct Category {
    id: u64,
    name: String,
    badge: String,
    values: Vec<Value>,
}

#[derive(Serialize)]
pub struct Value {
    id: u64,
    name: String,
    icon: String,
    item_id: Option<i32>,
    is_limited: bool,
    credit_value: Option<String>,
    currency_value: Option<String>,
    currency_type: i64,
}

#[derive(Serialize)]
pub struct ValueWithHoldings {
    #[serde(flatten)]
    value: Value,
    holdings: Vec<Holding>,
}

#[derive(Serialize)]
pub struct Holding {
    user: Option<PublicUser>,
    count: i64,
}

pub async fn index(Query(filters): Query<RareValueFilters>) -> laravel::Result<Json<Data<Vec<Category>>>> {
    let category_id = category_filter(filters.category.as_deref())?;
    if filters
        .search
        .as_ref()
        .is_some_and(|search| search.chars().count() > 255)
    {
        invalid!(search => "The search field must not be greater than 255 characters.");
    }

    let categories = RareValueCategory::query()
        .when_some(category_id, |query, id| query.filter(RareValueCategory::id.eq(id)))
        .order_by(RareValueCategory::priority)
        .order_by(RareValueCategory::id)
        .get()
        .await?;
    let values = RareValue::query()
        .filter(RareValue::category_id.is_in(categories.keys()))
        .when_some(filters.search.as_deref(), |query, search| {
            query.filter(RareValue::name.contains(search))
        })
        .order_by(RareValue::id)
        .get()
        .await?;

    let mut values = present(values).await?;
    let categories = categories
        .into_iter()
        .map(|category| Category {
            values: values.remove(&category.id).unwrap_or_default(),
            id: category.id,
            name: category.name,
            badge: category.badge,
        })
        .filter(|category| filters.search.is_none() || !category.values.is_empty())
        .collect();

    Ok(Json(Data::new(categories)))
}

pub async fn show(rare_value: RareValue) -> laravel::Result<Json<Data<ValueWithHoldings>>> {
    let holdings = holdings(&rare_value).await?;
    let value = present(vec![rare_value])
        .await?
        .into_values()
        .flatten()
        .next()
        .or_abort(404)?;

    Ok(Json(Data::new(ValueWithHoldings { value, holdings })))
}

fn category_filter(category: Option<&str>) -> laravel::Result<Option<u64>> {
    let Some(category) = category else {
        return Ok(None);
    };
    let Ok(category) = category.trim().parse::<i64>() else {
        invalid!(category => "The category field must be an integer.");
    };
    if category < 1 {
        invalid!(category => "The category field must be at least 1.");
    }

    Ok(Some(category.unsigned_abs()))
}

/// Groups the values by category, in the shape PHP's `valueData` returns.
async fn present(values: Vec<RareValue>) -> laravel::Result<HashMap<u64, Vec<Value>>> {
    let settings = Settings::load().await?;
    let icons_path = settings
        .get("furniture_icons_path")
        .unwrap_or_default()
        .trim_end_matches('/');
    let limited = limited_editions(values.iter().filter_map(|value| value.item_id).collect()).await?;

    let mut grouped: HashMap<u64, Vec<Value>> = HashMap::new();
    for value in values {
        grouped.entry(value.category_id).or_default().push(Value {
            id: value.id,
            icon: url::to(&format!(
                "{icons_path}/{}",
                value.furniture_icon.trim_start_matches('/')
            )),
            is_limited: value
                .item_id
                .is_some_and(|item_id| limited.contains(&i64::from(item_id))),
            item_id: value.item_id,
            currency_type: php::int(&value.currency_type),
            name: value.name,
            credit_value: value.credit_value,
            currency_value: value.currency_value,
        });
    }

    Ok(grouped)
}

async fn limited_editions(item_ids: Vec<i32>) -> laravel::Result<HashSet<i64>> {
    if item_ids.is_empty() {
        return Ok(HashSet::new());
    }

    let furniture_ids: Vec<u32> = db::table("catalog_offer_products")
        .join(
            "catalog_offer_limited",
            col("catalog_offer_limited.offer_id").eq(col("catalog_offer_products.offer_id")),
        )
        .filter(col("catalog_offer_products.furniture_id").is_in(&item_ids))
        .pluck("catalog_offer_products.furniture_id")
        .await?;

    Ok(furniture_ids.into_iter().map(i64::from).collect())
}

async fn holdings(value: &RareValue) -> laravel::Result<Vec<Holding>> {
    let settings = Settings::load().await?;
    let item_id = value.item_id.unwrap_or_default();
    let ttl = php::int(settings.get("cache_timer").unwrap_or_default());

    let counts = if is_truthy(settings.get("enable_caching")) && ttl > 0 {
        cache::remember(&format!("rareItems_{}", value.id), ttl.seconds(), async || {
            counts(item_id).await
        })
        .await?
    } else {
        counts(item_id).await?
    };

    let users: HashMap<i32, User> = User::query()
        .filter(User::id.is_in(counts.iter().map(|(user_id, _)| *user_id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user))
        .collect();

    Ok(counts
        .into_iter()
        .map(|(user_id, count)| Holding {
            user: users.get(&user_id).map(PublicUser::from),
            count,
        })
        .collect())
}

async fn counts(item_id: i32) -> laravel::Result<Vec<(i32, i64)>> {
    db::table("items")
        .select(("user_id", col("*").count().alias("item_count")))
        .filter(col("base_item").eq(item_id))
        .group_by(["user_id"])
        .order_by(col("item_count").desc())
        .order_by("user_id")
        .limit(MAX_HOLDERS)
        .get::<(i32, i64)>()
        .await
}

/// PHP casts a setting to `bool`, so only an empty string and `"0"` are false.
fn is_truthy(setting: Option<&str>) -> bool {
    setting.is_some_and(|value| !value.is_empty() && value != "0")
}

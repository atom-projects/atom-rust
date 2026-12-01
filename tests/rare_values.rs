use app::http::handlers::rare_values;
use app::models::{RareValue, RareValueCategory, User};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .upsert(values! { key: key, value: value, comment: "" }, ["key"], ["value"])
        .await?;

    Ok(())
}

async fn furniture(name: &str) -> laravel::Result<i32> {
    let id = db::table("furniture")
        .insert_get_id(values! { item_name: name }, "id")
        .await?;

    Ok(i32::try_from(id).unwrap())
}

async fn limited_furniture(name: &str) -> laravel::Result<i32> {
    let furniture_id = furniture(name).await?;
    let offer_id = db::table("catalog_offers")
        .insert_get_id(values! { localization_key: name }, "id")
        .await?;
    db::table("catalog_offer_products")
        .insert(values! { offer_id: offer_id, position: 0, product_type: "furni", furniture_id: furniture_id })
        .await?;
    db::table("catalog_offer_limited")
        .insert(values! { offer_id: offer_id, stack: 10 })
        .await?;

    Ok(furniture_id)
}

async fn give_items(user: &User, furniture_id: i32, count: usize) -> laravel::Result<()> {
    let rows: Vec<_> = (0..count)
        .map(|_| values! { user_id: user.id, base_item: furniture_id, extra_data: "" })
        .collect();
    db::table("items").insert(rows).await?;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_see_rare_values(app: Application) -> laravel::Result<()> {
    let value = RareValue::factory().create().await?;

    app.get(route!(rare_values::index)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get(route!(rare_values::show, &value)?)
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn categories_list_their_values_by_priority(app: Application) -> laravel::Result<()> {
    set_setting("furniture_icons_path", "https://images.example.com/furniture/").await?;
    let player = User::factory().create().await?;
    let limited_id = limited_furniture("limited_chair").await?;
    let second = create!(RareValueCategory::factory() { name: "Second", badge: "SEC", priority: 2 }).await?;
    let first = create!(RareValueCategory::factory() { name: "Limited rares", badge: "LTD", priority: 1 }).await?;
    let limited = create!(RareValue::factory() {
        category: &first,
        item_id: Some(limited_id),
        name: "Limited chair",
        furniture_icon: "/chair.png",
        credit_value: Some("150".to_owned()),
        currency_value: None::<String>,
    })
    .await?;
    let unlinked =
        create!(RareValue::factory() { category: &first, name: "Unlinked chair", currency_type: "5" }).await?;
    create!(RareValue::factory() { category: &second, name: "Other" }).await?;

    app.get(route!(rare_values::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.id", first.id)
        .assert_json_path("data.0.name", "Limited rares")
        .assert_json_path("data.0.badge", "LTD")
        .assert_json_path("data.1.id", second.id)
        .assert_json(json!({ "data": [{ "values": [
            {
                "id": limited.id,
                "name": "Limited chair",
                "icon": "https://images.example.com/furniture/chair.png",
                "item_id": limited_id,
                "is_limited": true,
                "credit_value": "150",
                "currency_value": null,
                "currency_type": 0,
            },
            {
                "id": unlinked.id,
                "item_id": null,
                "is_limited": false,
                "currency_type": 5,
            },
        ] }] }));

    Ok(())
}

#[laravel::test]
async fn icons_without_a_configured_path_point_at_this_host(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let value = RareValue::factory().create().await?;

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.icon", "http://localhost:8000/chair.png");

    Ok(())
}

#[laravel::test]
async fn searching_keeps_only_matching_values_and_their_categories(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let thrones = create!(RareValueCategory::factory() { priority: 1 }).await?;
    let dragons = create!(RareValueCategory::factory() { priority: 2 }).await?;
    let throne = create!(RareValue::factory() { category: &thrones, name: "Gold throne" }).await?;
    create!(RareValue::factory() { category: &thrones, name: "Silver lamp" }).await?;
    create!(RareValue::factory() { category: &dragons, name: "Ice dragon" }).await?;

    app.get(format!("{}?search=throne", route!(rare_values::index)?))
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", thrones.id)
        .assert_json_count_at("data.0.values", 1)
        .assert_json_path("data.0.values.0.id", throne.id);

    app.get(format!("{}?search=%25", route!(rare_values::index)?))
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 0);

    Ok(())
}

#[laravel::test]
async fn a_category_filter_returns_only_that_category(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let wanted = RareValueCategory::factory().create().await?;
    RareValueCategory::factory().create().await?;

    app.get(format!("{}?category={}", route!(rare_values::index)?, wanted.id))
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", wanted.id);

    Ok(())
}

#[laravel::test]
async fn invalid_filters_are_rejected(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for query in ["category=abc", "category=0", &format!("search={}", "a".repeat(256))] {
        let field = query.split('=').next().unwrap();

        app.get(format!("{}?{query}", route!(rare_values::index)?))
            .acting_as(&player)
            .header("accept", "application/json")
            .await
            .assert_unprocessable()
            .assert_invalid(&[field]);
    }

    Ok(())
}

#[laravel::test]
async fn a_value_shows_who_holds_it_without_private_data(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let collector = User::factory().online().create().await?;
    let furniture_id = furniture("throne").await?;
    let value = create!(RareValue::factory() { item_id: Some(furniture_id) }).await?;
    give_items(&player, furniture_id, 1).await?;
    give_items(&collector, furniture_id, 3).await?;

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.id", value.id)
        .assert_json_path("data.is_limited", false)
        .assert_json_count_at("data.holdings", 2)
        .assert_json(json!({ "data": { "holdings": [
            {
                "user": {
                    "id": collector.id,
                    "username": collector.username,
                    "motto": "I love Atom hotel",
                    "look": collector.look,
                    "online": true,
                },
                "count": 3,
            },
            { "user": { "id": player.id }, "count": 1 },
        ] } }))
        .assert_json_missing_path("data.holdings.0.user.mail");

    Ok(())
}

#[laravel::test]
async fn a_missing_value_is_not_found(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.get("/api/v1/rare-values/999999999")
        .acting_as(&player)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn holdings_are_cached_when_caching_is_enabled(app: Application) -> laravel::Result<()> {
    set_setting("enable_caching", "1").await?;
    set_setting("cache_timer", "60").await?;
    let player = User::factory().create().await?;
    let furniture_id = furniture("throne").await?;
    let value = create!(RareValue::factory() { item_id: Some(furniture_id) }).await?;
    give_items(&player, furniture_id, 1).await?;

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_json_path("data.holdings.0.count", 1);
    give_items(&player, furniture_id, 1).await?;

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_json_path("data.holdings.0.count", 1);

    app.travel(61.seconds());

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_json_path("data.holdings.0.count", 2);

    Ok(())
}

#[laravel::test]
async fn holdings_are_fresh_when_caching_is_disabled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let furniture_id = furniture("throne").await?;
    let value = create!(RareValue::factory() { item_id: Some(furniture_id) }).await?;
    give_items(&player, furniture_id, 1).await?;

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_json_path("data.holdings.0.count", 1);
    give_items(&player, furniture_id, 1).await?;

    app.get(route!(rare_values::show, &value)?)
        .acting_as(&player)
        .await
        .assert_json_path("data.holdings.0.count", 2);

    Ok(())
}

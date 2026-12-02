use app::http::handlers::{home_shop, homes};
use app::models::{HomeCategory, HomeItem, User, UserHomeItem, UserHomeMessage, UserHomeRating};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

async fn give(owner: &User, item: &HomeItem) -> laravel::Result<UserHomeItem> {
    create!(UserHomeItem::factory() {
        user: owner,
        home_item: item,
    })
    .await
}

async fn place(owner: &User, item: &HomeItem) -> laravel::Result<UserHomeItem> {
    create!(UserHomeItem::factory() {
        user: owner,
        home_item: item,
        placed: true,
    })
    .await
}

async fn widget(owner: &User, name: &str) -> laravel::Result<UserHomeItem> {
    let definition = HomeItem::factory().widget(name).create().await?;

    place(owner, &definition).await
}

async fn duckets(user: &User) -> laravel::Result<Option<i32>> {
    db::table("user_currencies")
        .filter(col("user_id").eq(user.id) & col("type").eq(0))
        .value("amount")
        .await
}

async fn enable_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: key, value: value, comment: "" })
        .await?;

    Ok(())
}

#[laravel::test]
async fn guests_view_a_players_home(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() {
        account_created: civil::date(2024, 1, 2).at(3, 4, 5, 0),
    })
    .await?;
    let sticker = place(&owner, &HomeItem::factory().create().await?).await?;
    let background = place(&owner, &HomeItem::factory().background().create().await?).await?;
    give(&owner, &HomeItem::factory().create().await?).await?;

    app.get(route!(homes::show, &owner)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.user.id", owner.id)
        .assert_json_path("data.user.username", owner.username.as_str())
        .assert_json_missing_path("data.user.mail")
        .assert_json_path("data.member_since", "2024-01-02T03:04:05+00:00")
        .assert_json_path("data.active_background.id", background.id)
        .assert_json_path("data.active_background.definition.type", "b")
        .assert_json_count_at("data.items", 1)
        .assert_json_path("data.items.0.id", sticker.id)
        .assert_json_path("data.items.0.placed", true)
        .assert_json_path("data.items.0.definition.type", "s")
        .assert_json_path("data.items.0.definition.price", 10)
        .assert_json_path("data.items.0.definition.currency", -1)
        .assert_json_path("data.items.0.definition.widget_type", json!(null))
        .assert_json_path_where("data.items.0.definition.image", |image: String| {
            image.starts_with("http") && image.ends_with("/storage/home-items/sticker.png")
        });

    Ok(())
}

#[laravel::test]
async fn a_home_without_a_background_or_items_is_empty(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.get(route!(homes::show, &owner)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.active_background", json!(null))
        .assert_json_count_at("data.items", 0);

    Ok(())
}

#[laravel::test]
async fn an_unknown_home_is_not_found(app: Application) -> laravel::Result<()> {
    app.get("/api/v1/homes/nobody-has-this-name")
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_profile_widget_shows_the_public_owner(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Profile").await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.id", item.id)
        .assert_json_path("data.type", "my-profile")
        .assert_json_path("data.supported", true)
        .assert_json_path("data.content.username", owner.username.as_str())
        .assert_json_path("data.content.motto", "I love Atom hotel")
        .assert_json_missing_path("data.content.mail");

    Ok(())
}

#[laravel::test]
async fn a_widget_from_another_home_is_not_found(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let item = widget(&other, "My Profile").await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_unplaced_widget_is_only_visible_to_its_owner(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let definition = HomeItem::factory().widget("My Profile").create().await?;
    let item = give(&owner, &definition).await?;
    let url = route!(homes::widgets::show, &owner, &item)?;

    app.get(&url).json(json!({})).await.assert_not_found();
    app.get(&url)
        .acting_as(&User::factory().create().await?)
        .json(json!({}))
        .await
        .assert_not_found();
    app.get(&url).acting_as(&owner).json(json!({})).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_item_that_is_not_a_known_widget_is_not_found(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let sticker = place(&owner, &HomeItem::factory().create().await?).await?;
    let unknown = widget(&owner, "My Pets").await?;

    app.get(route!(homes::widgets::show, &owner, &sticker)?)
        .json(json!({}))
        .await
        .assert_not_found();
    app.get(route!(homes::widgets::show, &owner, &unknown)?)
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_rooms_widget_lists_the_owners_rooms(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Rooms").await?;
    db::table("navigator_categories").insert(values! { id: 0 }).await?;
    db::table("room_models")
        .insert(values! { id: "model_a", door_x: 0, door_y: 0, door_z: 0.0, heightmap: "0" })
        .await?;
    db::table("rooms")
        .insert(values! {
            caption: "Cosy lounge",
            owner: owner.id,
            description: "Come in",
            state: "locked",
            model_name: "model_a",
        })
        .await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.type", "my-rooms")
        .assert_json_path("data.content.0.name", "Cosy lounge")
        .assert_json_path("data.content.0.description", "Come in")
        .assert_json_path("data.content.0.state", "locked");

    Ok(())
}

#[laravel::test]
async fn the_badges_widget_pages_the_owners_badges(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Badges").await?;
    for index in 0..17 {
        db::table("user_badges")
            .insert(values! { user_id: owner.id, badge_id: format!("B{index:02}"), badge_slot: 0 })
            .await?;
    }
    db::table("user_badges")
        .filter(col("badge_id").eq("B16"))
        .update(values! { badge_slot: 2 })
        .await?;
    let url = route!(homes::widgets::show, &owner, &item)?;

    app.get(&url)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.type", "my-badges")
        .assert_json_path("data.content.items.0.code", "B16")
        .assert_json_path("data.content.items.0.slot", 2)
        .assert_json_count_at("data.content.items", 16)
        .assert_json_path("data.content.current_page", 1)
        .assert_json_path("data.content.last_page", 2)
        .assert_json_path("data.content.total", 17);

    app.get(format!("{url}?badges_page=2"))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data.content.items", 1)
        .assert_json_path("data.content.items.0.code", "B00")
        .assert_json_path("data.content.current_page", 2);

    Ok(())
}

#[laravel::test]
async fn the_friends_widget_lists_friends_by_name(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Friends").await?;
    let zed = create!(User::factory().online() { username: "zed-friend" }).await?;
    let amy = create!(User::factory() { username: "amy-friend" }).await?;
    User::factory().create().await?;
    db::table("messenger_friendships")
        .insert([
            values! { user_one_id: owner.id, user_two_id: zed.id },
            values! { user_one_id: amy.id, user_two_id: owner.id },
        ])
        .await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.type", "my-friends")
        .assert_json_path("data.content.total", 2)
        .assert_json_path(
            "data.content.items.0",
            json!({
                "id": amy.id,
                "username": "amy-friend",
                "motto": "I love Atom hotel",
                "look": amy.look,
                "online": false,
            }),
        )
        .assert_json_path("data.content.items.1.username", "zed-friend")
        .assert_json_path("data.content.items.1.online", true);

    Ok(())
}

#[laravel::test]
async fn the_rating_widget_sums_up_the_ratings(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Rating").await?;
    for rating in [5, 4, 2] {
        create!(UserHomeRating::factory() { rated_user: &owner, rating }).await?;
    }

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.content", json!({ "average": 3.7, "total": 3, "positive": 2 }));

    Ok(())
}

#[laravel::test]
async fn the_rating_widget_of_an_unrated_home_is_zero(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Rating").await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.content", json!({ "average": 0.0, "total": 0, "positive": 0 }));

    Ok(())
}

#[laravel::test]
async fn the_guestbook_widget_lists_the_newest_messages_first(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let author = User::factory().create().await?;
    let item = widget(&owner, "My Guestbook").await?;
    create!(UserHomeMessage::factory() { user: &author, recipient_user: &owner, content: "First" }).await?;
    app.travel(1.minutes());
    let newest =
        create!(UserHomeMessage::factory() { user: &author, recipient_user: &owner, content: "Second" }).await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.type", "my-guestbook")
        .assert_json_count_at("data.content", 2)
        .assert_json_path("data.content.0.id", newest.id)
        .assert_json_path("data.content.0.content", "Second")
        .assert_json_path_where("data.content.0.created_at", |created_at: String| {
            created_at.ends_with("+00:00")
        })
        .assert_json_path("data.content.0.author.username", author.username.as_str())
        .assert_json_missing_path("data.content.0.author.mail")
        .assert_json_path("data.content.1.content", "First");

    Ok(())
}

#[laravel::test]
async fn the_guestbook_widget_shows_the_fifty_newest_messages(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let author = User::factory().create().await?;
    let item = widget(&owner, "My Guestbook").await?;
    for _ in 0..51 {
        create!(UserHomeMessage::factory() { user: &author, recipient_user: &owner }).await?;
    }

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data.content", 50);

    Ok(())
}

#[laravel::test]
async fn the_groups_widget_is_not_supported(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = widget(&owner, "My Groups").await?;

    app.get(route!(homes::widgets::show, &owner, &item)?)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.type", "my-groups")
        .assert_json_path("data.supported", false)
        .assert_json_path("data.content", json!(null));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_open_the_home_shop(app: Application) -> laravel::Result<()> {
    app.get(route!(home_shop::show)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn the_home_shop_lists_categories_and_enabled_items(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;
    let second = create!(HomeCategory::factory() { name: "Stickers", order: 2 }).await?;
    let first = create!(HomeCategory::factory() {
        name: "Theme artwork",
        icon: "home-items/custom-category.png",
        order: -1,
    })
    .await?;
    let item = create!(HomeItem::factory().widget("My Rooms") {
        home_category_id: first.id,
        image: "https://cdn.example.com/rooms.png",
        order: 1,
    })
    .await?;
    let note = create!(HomeItem::factory().note() { image: "", order: 0 }).await?;
    let hidden = HomeItem::factory().disabled().create().await?;

    app.get(route!(home_shop::show)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.categories.0.id", first.id)
        .assert_json_path("data.categories.0.name", "Theme artwork")
        .assert_json_path_where("data.categories.0.icon", |icon: String| {
            icon.starts_with("http") && icon.ends_with("/storage/home-items/custom-category.png")
        })
        .assert_json_path("data.categories.1.id", second.id)
        .assert_json_path("data.categories.1.icon", json!(null))
        .assert_json_count_at("data.items", 2)
        .assert_json_path("data.items.0.id", note.id)
        .assert_json_path("data.items.0.type", "n")
        .assert_json_path("data.items.0.image", json!(null))
        .assert_json_path("data.items.1.id", item.id)
        .assert_json_path("data.items.1.category_id", first.id)
        .assert_json_path("data.items.1.image", "https://cdn.example.com/rooms.png")
        .assert_json_path("data.items.1.widget_type", "my-rooms")
        .assert_json_missing(json!({ "id": hidden.id }));

    Ok(())
}

#[laravel::test]
async fn only_the_owner_reads_the_home_inventory(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stored = give(&owner, &HomeItem::factory().create().await?).await?;
    place(&owner, &HomeItem::factory().create().await?).await?;
    let url = route!(homes::inventory::index, &owner)?;

    app.get(&url).json(json!({})).await.assert_unauthorized();
    app.get(&url)
        .acting_as(&User::factory().create().await?)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.get(&url)
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_count_at("data", 1)
        .assert_json_path("data.0.id", stored.id)
        .assert_json_path("data.0.placed", false)
        .assert_json_path("data.0.definition.price", 10);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_save_a_home(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.put(route!(homes::update, &owner)?)
        .json(json!({ "backgroundId": 0, "items": [] }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_cannot_save_another_players_home(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = create!(UserHomeItem::factory() { user: &owner, x: 10, placed: true }).await?;

    app.put(route!(homes::update, &owner)?)
        .acting_as(&User::factory().create().await?)
        .json(json!({ "backgroundId": 0, "items": [{ "id": item.id, "x": 999, "y": 999, "z": 9 }] }))
        .await
        .assert_forbidden();

    assert_eq!(UserHomeItem::find_or_fail(item.id).await?.x, 10);

    Ok(())
}

#[laravel::test]
async fn the_owner_saves_item_positions(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let note = give(&owner, &HomeItem::factory().note().create().await?).await?;
    let sticker = place(&owner, &HomeItem::factory().create().await?).await?;

    app.put(route!(homes::update, &owner)?)
        .acting_as(&owner)
        .json(json!({
            "backgroundId": 0,
            "items": [
                {
                    "id": note.id, "x": 120, "y": 80, "z": 2, "placed": true, "is_reversed": true,
                    "theme": "note-blue", "extra_data": "<b>Hello</b> home<script>alert(1)</script>",
                },
                { "id": sticker.id, "x": 2000, "y": 0, "z": 1000 },
            ],
        }))
        .await
        .assert_no_content();

    let note = UserHomeItem::find_or_fail(note.id).await?;
    assert!(note.placed);
    assert!(note.is_reversed);
    assert_eq!((note.x, note.y, note.z), (120, 80, 2));
    assert_eq!(note.theme.as_deref(), Some("note-blue"));
    assert_eq!(note.extra_data.as_deref(), Some("Hello homealert(1)"));

    let sticker = UserHomeItem::find_or_fail(sticker.id).await?;
    assert!(sticker.placed);
    assert_eq!((sticker.x, sticker.y, sticker.z), (2000, 0, 1000));
    assert_eq!(sticker.theme, None);

    Ok(())
}

#[laravel::test]
async fn saving_resets_the_theme_and_clears_stored_notes(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let definition = HomeItem::factory().note().create().await?;
    let note = create!(UserHomeItem::factory() {
        user: &owner,
        home_item: &definition,
        placed: true,
        theme: "note-pink",
        extra_data: "Old text",
    })
    .await?;

    app.put(route!(homes::update, &owner)?)
        .acting_as(&owner)
        .json(json!({ "backgroundId": 0, "items": [{ "id": note.id, "x": 1, "y": 2, "z": 3, "placed": false }] }))
        .await
        .assert_no_content();

    let note = UserHomeItem::find_or_fail(note.id).await?;
    assert!(!note.placed);
    assert_eq!(note.theme.as_deref(), Some("note"));
    assert_eq!(note.extra_data.as_deref(), Some(""));

    Ok(())
}

#[laravel::test]
async fn saving_skips_items_of_other_players(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let foreign = create!(UserHomeItem::factory() { x: 10 }).await?;

    app.put(route!(homes::update, &owner)?)
        .acting_as(&owner)
        .json(json!({ "backgroundId": 0, "items": [{ "id": foreign.id, "x": 500, "y": 1, "z": 1 }] }))
        .await
        .assert_no_content();

    assert_eq!(UserHomeItem::find_or_fail(foreign.id).await?.x, 10);

    Ok(())
}

#[laravel::test]
async fn saving_swaps_the_background(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let old = place(&owner, &HomeItem::factory().background().create().await?).await?;
    let new = give(&owner, &HomeItem::factory().background().create().await?).await?;

    app.put(route!(homes::update, &owner)?)
        .acting_as(&owner)
        .json(json!({ "backgroundId": new.id }))
        .await
        .assert_no_content();

    assert!(!UserHomeItem::find_or_fail(old.id).await?.placed);
    assert!(UserHomeItem::find_or_fail(new.id).await?.placed);

    Ok(())
}

#[laravel::test]
async fn saving_a_home_validates_the_layout(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let url = route!(homes::update, &owner)?;

    app.put(&url)
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["backgroundId"]);

    app.put(&url)
        .acting_as(&owner)
        .json(json!({
            "backgroundId": -1,
            "items": [
                { "x": 2001, "y": -1, "z": 1001, "theme": "a-theme-that-is-too-long", "extra_data": "a".repeat(2001) },
                { "id": 0, "x": 0, "y": 0, "z": 0 },
            ],
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&[
            "backgroundId",
            "items.0.id",
            "items.0.x",
            "items.0.y",
            "items.0.z",
            "items.0.theme",
            "items.0.extra_data",
            "items.1.id",
        ]);

    let items: Vec<_> = (1..=201)
        .map(|id| json!({ "id": id, "x": 0, "y": 0, "z": 0 }))
        .collect();
    app.put(&url)
        .acting_as(&owner)
        .json(json!({ "backgroundId": 0, "items": items }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["items"]);

    Ok(())
}

#[laravel::test]
async fn guests_and_other_players_cannot_buy_for_a_home(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = HomeItem::factory().create().await?;
    let url = route!(homes::purchases::store, &owner)?;

    app.post(&url)
        .json(json!({ "item_id": item.id, "quantity": 1 }))
        .await
        .assert_unauthorized();
    app.post(&url)
        .acting_as(&User::factory().create().await?)
        .json(json!({ "item_id": item.id, "quantity": 1 }))
        .await
        .assert_forbidden();

    app.assert_database_count("user_home_items", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_owner_buys_items_with_credits(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().credits(100).await?;
    let item = HomeItem::factory().note().costs(10, -1).create().await?;

    app.post(route!(homes::purchases::store, &owner)?)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 3 }))
        .await
        .assert_status(201)
        .assert_json_path("data.id", item.id)
        .assert_json_path("data.type", "n")
        .assert_json_path("data.total_bought", 3);

    assert_eq!(User::find_or_fail(owner.id).await?.credits, Some(70));
    assert_eq!(HomeItem::find_or_fail(item.id).await?.total_bought, 3);
    app.assert_database_count("user_home_items", 3).await;
    app.assert_database_has(
        "user_home_items",
        json!({ "user_id": owner.id, "home_item_id": item.id, "placed": false, "theme": "note" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_owner_buys_items_with_duckets(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    db::table("user_currencies")
        .insert(values! { user_id: owner.id, "type": 0, amount: 100 })
        .await?;
    let item = HomeItem::factory().costs(25, 0).create().await?;

    app.post(route!(homes::purchases::store, &owner)?)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 2 }))
        .await
        .assert_status(201);

    assert_eq!(duckets(&owner).await?, Some(50));
    app.assert_database_count("user_home_items", 2).await;

    Ok(())
}

#[laravel::test]
async fn a_buyer_without_enough_balance_is_rejected(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let item = HomeItem::factory().costs(25, 0).create().await?;

    app.post(route!(homes::purchases::store, &owner)?)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 1 }))
        .await
        .assert_unprocessable()
        .assert_json(json!({
            "code": "purchase_rejected",
            "message": "You don't have enough duckets to buy this item.",
        }));

    assert_eq!(duckets(&owner).await?, None);
    assert_eq!(HomeItem::find_or_fail(item.id).await?.total_bought, 0);
    app.assert_database_count("user_home_items", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_online_buyer_is_rejected(app: Application) -> laravel::Result<()> {
    let owner = User::factory().online().create().credits(100).await?;
    let item = HomeItem::factory().create().await?;

    app.post(route!(homes::purchases::store, &owner)?)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "You must be offline to buy this item.");

    assert_eq!(User::find_or_fail(owner.id).await?.credits, Some(100));

    Ok(())
}

#[laravel::test]
async fn purchase_limits_are_enforced(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().credits(1000).await?;
    let item = HomeItem::factory().limited(3).create().await?;
    let url = route!(homes::purchases::store, &owner)?;

    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 1 }))
        .await
        .assert_status(201);
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 3 }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "You can't buy more than 2 of this item.");
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 2 }))
        .await
        .assert_status(201);
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": item.id, "quantity": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "This item exceeded the purchase limit.");

    assert_eq!(HomeItem::find_or_fail(item.id).await?.total_bought, 3);
    assert_eq!(User::find_or_fail(owner.id).await?.credits, Some(970));

    Ok(())
}

#[laravel::test]
async fn backgrounds_and_widgets_are_sold_once(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().credits(1000).await?;
    let background = HomeItem::factory().background().create().await?;
    let profile = HomeItem::factory().widget("My Profile").create().await?;
    give(&owner, &background).await?;
    let url = route!(homes::purchases::store, &owner)?;

    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": background.id, "quantity": 1 }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "You already have this item in your inventory.");
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": profile.id, "quantity": 2 }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "You can buy this item only once.");

    assert_eq!(User::find_or_fail(owner.id).await?.credits, Some(1000));
    app.assert_database_count("user_home_items", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_purchase_needs_an_enabled_item_and_a_quantity(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let hidden = HomeItem::factory().disabled().create().await?;
    let url = route!(homes::purchases::store, &owner)?;

    app.post(&url)
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["item_id", "quantity"]);
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": hidden.id, "quantity": 0 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["item_id", "quantity"]);
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "item_id": hidden.id, "quantity": 101 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["quantity"]);

    Ok(())
}

#[laravel::test]
async fn guests_and_owners_cannot_sign_a_guestbook(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let url = route!(homes::messages::store, &owner)?;

    app.post(&url)
        .json(json!({ "content": "Hi" }))
        .await
        .assert_unauthorized();
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "content": "Hi" }))
        .await
        .assert_forbidden();

    app.assert_database_count("user_home_messages", 0).await;

    Ok(())
}

#[laravel::test]
async fn visitors_sign_a_guestbook_without_markup(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;

    app.post(route!(homes::messages::store, &owner)?)
        .acting_as(&visitor)
        .json(json!({ "content": "<b>Nice</b> home <a href=\"x\">!</a>" }))
        .await
        .assert_status(201);

    app.assert_database_has(
        "user_home_messages",
        json!({ "user_id": visitor.id, "recipient_user_id": owner.id, "content": "Nice home !" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn visitors_sign_a_guestbook_once_a_minute(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    let url = route!(homes::messages::store, &owner)?;

    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "content": "First message" }))
        .await
        .assert_status(201);
    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "content": "Second message" }))
        .await
        .assert_too_many_requests()
        .assert_json_path("message", "You are sending messages too fast.");

    app.assert_database_count("user_home_messages", 1).await;

    app.travel(61.seconds());

    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "content": "Third message" }))
        .await
        .assert_status(201);

    Ok(())
}

#[laravel::test]
async fn a_guestbook_message_is_validated(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    let url = route!(homes::messages::store, &owner)?;

    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "content": "" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["content"]);
    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "content": "a".repeat(501) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["content"]);

    app.assert_database_count("user_home_messages", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_word_filter_rejects_guestbook_messages(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    enable_setting("website_wordfilter_enabled", "1").await?;
    enable_setting("hotel_name", "Atom").await?;
    db::table("website_wordfilter")
        .insert(values! { word: "badword" })
        .await?;

    app.post(route!(homes::messages::store, &owner)?)
        .acting_as(&visitor)
        .json(json!({ "content": "What a BadWord home" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("content", "You entered something that is not allowed on Atom")]);

    app.assert_database_count("user_home_messages", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_word_filter_is_off_unless_enabled(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    db::table("website_wordfilter")
        .insert(values! { word: "badword" })
        .await?;

    app.post(route!(homes::messages::store, &owner)?)
        .acting_as(&visitor)
        .json(json!({ "content": "What a badword home" }))
        .await
        .assert_status(201);

    Ok(())
}

#[laravel::test]
async fn guests_and_owners_cannot_rate_a_home(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let url = route!(homes::ratings::store, &owner)?;

    app.post(&url).json(json!({ "rating": 5 })).await.assert_unauthorized();
    app.post(&url)
        .acting_as(&owner)
        .json(json!({ "rating": 5 }))
        .await
        .assert_forbidden();

    app.assert_database_count("user_home_ratings", 0).await;

    Ok(())
}

#[laravel::test]
async fn visitors_rate_a_home_once(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    let url = route!(homes::ratings::store, &owner)?;

    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "rating": 5 }))
        .await
        .assert_no_content();
    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "rating": 2 }))
        .await
        .assert_no_content();

    app.assert_database_count("user_home_ratings", 1).await;
    app.assert_database_has(
        "user_home_ratings",
        json!({ "user_id": visitor.id, "rated_user_id": owner.id, "rating": 2 }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_rating_is_between_one_and_five(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    let url = route!(homes::ratings::store, &owner)?;

    for rating in [json!(0), json!(6), json!(null)] {
        app.post(&url)
            .acting_as(&visitor)
            .json(json!({ "rating": rating }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["rating"]);
    }

    app.assert_database_count("user_home_ratings", 0).await;

    Ok(())
}

#[laravel::test]
async fn ratings_are_throttled(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let visitor = User::factory().create().await?;
    let url = route!(homes::ratings::store, &owner)?;

    for _ in 0..10 {
        app.post(&url)
            .acting_as(&visitor)
            .json(json!({ "rating": 4 }))
            .await
            .assert_no_content();
    }

    app.post(&url)
        .acting_as(&visitor)
        .json(json!({ "rating": 4 }))
        .await
        .assert_too_many_requests();

    Ok(())
}

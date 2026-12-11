use app::http::handlers::{shop, shop_purchases, shop_vouchers};
use app::models::{
    Role, ShopCategory, ShopItem, ShopItemType, ShopPackage, ShopPackageItem, ShopPurchase, ShopVoucher, User,
};
use app::services::rcon::RconClient;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::model::{create, joined};
use laravel::testing::prelude::*;
use laravel::url;

async fn starter_bundle() -> laravel::Result<ShopPackage> {
    let package = ShopPackage::factory().create().await?;
    let credits = ShopItem::factory().create().await?;

    attach(&package, &credits, 2).await?;

    Ok(package)
}

async fn attach(package: &ShopPackage, item: &ShopItem, quantity: u32) -> laravel::Result<()> {
    package
        .items()
        .attach((item, joined!(ShopPackageItem { quantity })))
        .await?;

    Ok(())
}

async fn reward(kind: ShopItemType, value: &str) -> laravel::Result<ShopItem> {
    ShopItem::factory().create().kind(kind).type_value(value).await
}

async fn buyer(balance: u64) -> laravel::Result<User> {
    User::factory().ranked(1_u32).create().website_balance(balance).await
}

async fn credits_of(user: &User) -> laravel::Result<i32> {
    Ok(User::find_or_fail(user.id).await?.credits.unwrap_or_default())
}

async fn balance_of(user: &User) -> laravel::Result<u64> {
    Ok(User::find_or_fail(user.id).await?.website_balance)
}

async fn enable_setting(key: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .insert(values! { key: key, value: "1", comment: "" })
        .await?;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_browse_the_shop(app: Application) -> laravel::Result<()> {
    app.get(route!(shop::index)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn the_shop_lists_active_categories_and_every_package_with_its_items(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;
    let category = ShopCategory::factory().create().icon("/assets/images/shop.png").await?;
    let hidden = ShopCategory::factory().create().is_active(false).await?;
    ShopCategory::factory().create().await?;
    let package = ShopPackage::factory()
        .create()
        .website_shop_category_id(category.id)
        .image("shop/bundle.png")
        .stock(3_u32)
        .limit_per_user(2_u32)
        .min_rank(1_u32)
        .await?;
    ShopPackage::factory()
        .create()
        .website_shop_category_id(hidden.id)
        .await?;
    let credits = ShopItem::factory().create().await?;
    attach(&package, &credits, 2).await?;

    app.get(route!(shop::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data.categories", 1)
        .assert_json_path(
            "data.categories.0",
            json!({ "id": category.id, "name": category.name, "slug": category.slug, "icon": "/assets/images/shop.png" }),
        )
        .assert_json_count_at("data.packages", 2)
        .assert_json_path(
            "data.packages.0",
            json!({
                "id": package.id,
                "name": "Starter Bundle",
                "description": null,
                "image": url::to("/storage/shop/bundle.png"),
                "price": { "amount_minor": 500, "currency": "USD" },
                "stock": 3,
                "is_giftable": true,
                "available": true,
                "min_rank": 1,
                "max_rank": null,
                "limit_per_user": 2,
                "items": [{ "id": credits.id, "name": "100 Credits", "image": null, "quantity": 2 }],
            }),
        );

    Ok(())
}

#[laravel::test]
async fn a_category_filter_lists_only_its_packages(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;
    let category = ShopCategory::factory().create().await?;
    let package = ShopPackage::factory()
        .create()
        .website_shop_category_id(category.id)
        .await?;
    ShopPackage::factory().create().await?;

    app.get(format!("{}?category={}", route!(shop::index)?, category.slug))
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data.packages", 1)
        .assert_json_path("data.packages.0.id", package.id);

    app.get(format!("{}?category=missing-category", route!(shop::index)?))
        .acting_as(&player)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn sold_out_and_scheduled_packages_are_marked_unavailable(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;
    ShopPackage::factory().create().stock(0_u32).sort_order(1_u32).await?;
    ShopPackage::factory()
        .create()
        .available_from(laravel::now().plus(1.day()).timestamp())
        .sort_order(2_u32)
        .await?;
    ShopPackage::factory()
        .create()
        .available_to(laravel::now().minus(1.day()).timestamp())
        .sort_order(3_u32)
        .await?;

    app.get(route!(shop::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_path("data.packages.0.available", false)
        .assert_json_path("data.packages.1.available", false)
        .assert_json_path("data.packages.2.available", false);

    Ok(())
}

#[laravel::test]
async fn guests_cannot_purchase_a_package(app: Application) -> laravel::Result<()> {
    let package = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_purchase_needs_a_valid_idempotency_key(app: Application) -> laravel::Result<()> {
    let player = buyer(2000).await?;
    let package = starter_bundle().await?;
    let url = route!(shop_purchases::store, &package)?;

    app.post(&url)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_invalid(&["idempotency_key"]);

    for key in ["has spaces", &"a".repeat(101)] {
        app.post(&url)
            .acting_as(&player)
            .header("idempotency-key", key)
            .json(json!({}))
            .await
            .assert_unprocessable()
            .assert_invalid(&["idempotency_key"]);
    }

    assert_eq!(balance_of(&player).await?, 2000);
    app.assert_database_count("website_shop_purchases", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_receiver_name_longer_than_25_characters_is_rejected(app: Application) -> laravel::Result<()> {
    let player = buyer(2000).await?;
    let package = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({ "receiver": "a".repeat(26) }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["receiver"]);

    Ok(())
}

#[laravel::test]
async fn an_unknown_package_is_not_found(app: Application) -> laravel::Result<()> {
    let player = buyer(2000).await?;

    app.post("/api/v1/shop/packages/999999999/purchases")
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_purchase_charges_the_buyer_and_delivers_the_items(app: Application) -> laravel::Result<()> {
    let player = buyer(2000).await?;
    let credits = credits_of(&player).await?;
    let package = starter_bundle().await?;

    let response = app
        .post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await;

    response
        .assert_created()
        .assert_json_path("data.package_name", "Starter Bundle")
        .assert_json_path("data.recipient_username", player.username.as_str())
        .assert_json_path("data.charged", json!({ "amount_minor": 500, "currency": "USD" }));

    let purchase = ShopPurchase::query()
        .filter(ShopPurchase::user_id.eq(player.id))
        .first_or_fail()
        .await?;
    response.assert_json_path("data.id", purchase.id);
    assert_eq!(purchase.website_shop_package_id, package.id);
    assert_eq!(purchase.gifted_to, None);
    assert_eq!(balance_of(&player).await?, 1500);
    assert_eq!(credits_of(&player).await?, credits + 200);

    Ok(())
}

#[laravel::test]
async fn a_retried_purchase_returns_the_same_receipt_and_charges_once(app: Application) -> laravel::Result<()> {
    let player = buyer(2000).await?;
    let package = ShopPackage::factory().create().stock(3_u32).await?;
    attach(&package, &ShopItem::factory().create().await?, 2).await?;
    let url = route!(shop_purchases::store, &package)?;

    let first = app
        .post(&url)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await;
    first.assert_created();

    app.post(&url)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_created()
        .assert_exact_json(first.json());

    app.post(&url)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({ "receiver": player.username }))
        .await
        .assert_status(409);

    assert_eq!(balance_of(&player).await?, 1500);
    assert_eq!(ShopPackage::find_or_fail(package.id).await?.stock, Some(2));
    app.assert_database_count("website_shop_purchases", 1).await;

    Ok(())
}

#[laravel::test]
async fn a_package_price_is_charged_exactly_in_minor_units(app: Application) -> laravel::Result<()> {
    let player = buyer(300).await?;
    let package = ShopPackage::factory().create().price(299_u32).await?;
    attach(&package, &ShopItem::factory().create().await?, 1).await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_created()
        .assert_json_path("data.charged.amount_minor", 299);

    assert_eq!(balance_of(&player).await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_buyer_without_enough_balance_is_rejected(app: Application) -> laravel::Result<()> {
    let player = buyer(100).await?;
    let credits = credits_of(&player).await?;
    let package = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "message",
            "You need to top-up your account with another USD 4.00 to purchase this package",
        );

    assert_eq!(balance_of(&player).await?, 100);
    assert_eq!(credits_of(&player).await?, credits);
    app.assert_database_count("website_shop_purchases", 0).await;

    Ok(())
}

#[laravel::test]
async fn the_per_user_purchase_limit_is_enforced(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let package = ShopPackage::factory().create().limit_per_user(1_u32).await?;
    attach(&package, &ShopItem::factory().create().await?, 1).await?;
    let url = route!(shop_purchases::store, &package)?;

    app.post(&url)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_created();

    app.post(&url)
        .acting_as(&player)
        .header("idempotency-key", "purchase-2")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "message",
            "You have already purchased this package the maximum number of times (1)",
        );

    assert_eq!(balance_of(&player).await?, 9500);
    app.assert_database_count("website_shop_purchases", 1).await;

    Ok(())
}

#[laravel::test]
async fn an_unavailable_package_cannot_be_purchased(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let sold_out = ShopPackage::factory().create().stock(0_u32).await?;
    let expired = ShopPackage::factory()
        .create()
        .available_to(laravel::now().minus(1.hour()).timestamp())
        .await?;

    for package in [sold_out, expired] {
        attach(&package, &ShopItem::factory().create().await?, 1).await?;

        app.post(route!(shop_purchases::store, &package)?)
            .acting_as(&player)
            .header("idempotency-key", format!("purchase-{}", package.id))
            .json(json!({}))
            .await
            .assert_unprocessable()
            .assert_json_path("message", "This package is no longer available");
    }

    assert_eq!(balance_of(&player).await?, 10_000);
    app.assert_database_count("website_shop_purchases", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_package_without_items_cannot_be_purchased(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let package = ShopPackage::factory().create().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "This package is currently unavailable");

    assert_eq!(balance_of(&player).await?, 10_000);

    Ok(())
}

#[laravel::test]
async fn a_gift_is_delivered_to_the_recipient_and_recorded(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let friend = buyer(0).await?;
    let credits = credits_of(&friend).await?;
    let package = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "gift-1")
        .json(json!({ "receiver": friend.username }))
        .await
        .assert_created()
        .assert_json_path("data.recipient_username", friend.username.as_str());

    assert_eq!(balance_of(&player).await?, 9500);
    assert_eq!(credits_of(&friend).await?, credits + 200);
    app.assert_database_has(
        "website_shop_purchases",
        json!({ "user_id": player.id, "gifted_to": friend.id, "website_shop_package_id": package.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn gifts_need_a_giftable_package_and_a_known_recipient(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let friend = buyer(0).await?;
    let personal = ShopPackage::factory().create().is_giftable(false).await?;
    attach(&personal, &ShopItem::factory().create().await?, 1).await?;
    let giftable = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &personal)?)
        .acting_as(&player)
        .header("idempotency-key", "gift-1")
        .json(json!({ "receiver": friend.username }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "This package is not giftable");

    app.post(route!(shop_purchases::store, &giftable)?)
        .acting_as(&player)
        .header("idempotency-key", "gift-2")
        .json(json!({ "receiver": "nobody-has-this-name" }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "Recipient not found");

    assert_eq!(balance_of(&player).await?, 10_000);
    app.assert_database_count("website_shop_purchases", 0).await;

    Ok(())
}

#[laravel::test]
async fn rank_limits_apply_to_the_recipient(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let staff = User::factory().ranked(7_u32).create().await?;
    let senior = ShopPackage::factory().create().min_rank(5_u32).await?;
    attach(&senior, &ShopItem::factory().create().await?, 1).await?;
    let junior = ShopPackage::factory().create().max_rank(3_u32).await?;
    attach(&junior, &ShopItem::factory().create().await?, 1).await?;

    app.post(route!(shop_purchases::store, &senior)?)
        .acting_as(&player)
        .header("idempotency-key", "rank-1")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "Your rank is too low to purchase this package");

    app.post(route!(shop_purchases::store, &junior)?)
        .acting_as(&player)
        .header("idempotency-key", "rank-2")
        .json(json!({ "receiver": staff.username }))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "The recipient's rank is too high to receive this package");

    assert_eq!(balance_of(&player).await?, 10_000);

    Ok(())
}

#[laravel::test]
async fn every_reward_type_is_delivered(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    create!(Role::factory() { security_level: 5 }).await?;
    let furniture = db::table("furniture")
        .insert_get_id(values! { item_name: "throne" }, "id")
        .await?;
    let package = ShopPackage::factory().create().await?;
    attach(&package, &reward(ShopItemType::Currency, "duckets:50").await?, 2).await?;
    attach(
        &package,
        &reward(ShopItemType::Furniture, &furniture.to_string()).await?,
        3,
    )
    .await?;
    attach(&package, &reward(ShopItemType::Badge, "TSTA; TSTB").await?, 1).await?;
    attach(&package, &reward(ShopItemType::Rank, "5").await?, 1).await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "rewards-1")
        .json(json!({}))
        .await
        .assert_created();

    app.assert_database_has(
        "user_currencies",
        json!({ "user_id": player.id, "type": 0, "amount": 100 }),
    )
    .await;
    let delivered = db::table("items")
        .filter(col("user_id").eq(player.id) & col("base_item").eq(furniture))
        .count()
        .await?;
    assert_eq!(delivered, 3);
    app.assert_database_has("user_badges", json!({ "user_id": player.id, "badge_id": "TSTA" }))
        .await;
    app.assert_database_has("user_badges", json!({ "user_id": player.id, "badge_id": "TSTB" }))
        .await;
    assert_eq!(User::find_or_fail(player.id).await?.rank, Some(5));

    Ok(())
}

async fn rank_package(rank: &str) -> laravel::Result<ShopPackage> {
    let package = ShopPackage::factory().create().await?;
    attach(&package, &reward(ShopItemType::Rank, rank).await?, 1).await?;

    Ok(package)
}

#[laravel::test]
async fn a_rank_item_gives_the_role_of_that_rank(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let vip = create!(Role::factory() { security_level: 3 }).await?;
    let package = rank_package("3").await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "rank-1")
        .json(json!({}))
        .await
        .assert_created();

    app.assert_database_has("user_roles", json!({ "user_id": player.id, "role_id": vip.id }))
        .await;
    assert_eq!(User::find_or_fail(player.id).await?.current_rank().await?, 3);
    assert_eq!(User::find_or_fail(player.id).await?.rank, Some(3));

    Ok(())
}

#[laravel::test]
async fn a_rank_item_is_refused_when_the_recipient_already_has_that_rank(app: Application) -> laravel::Result<()> {
    let player = User::factory()
        .ranked(4_u32)
        .create()
        .website_balance(10_000_u64)
        .await?;
    create!(Role::factory() { security_level: 2 }).await?;
    let package = rank_package("2").await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "rank-lower")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path(
            "message",
            "The account that receives this package already has this rank or a higher one",
        );

    assert_eq!(balance_of(&player).await?, 10_000);
    assert_eq!(User::find_or_fail(player.id).await?.current_rank().await?, 4);

    Ok(())
}

#[laravel::test]
async fn a_rank_item_cannot_give_a_staff_rank(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    create!(Role::factory() { security_level: 4, is_staff: true }).await?;
    let package = rank_package("4").await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "rank-staff")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "This package is currently unavailable");

    assert_eq!(balance_of(&player).await?, 10_000);
    assert_eq!(User::find_or_fail(player.id).await?.current_rank().await?, 1);

    Ok(())
}

#[laravel::test]
async fn an_online_recipient_is_alerted_and_disconnected_before_delivery(app: Application) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake().connected());
    let player = User::factory().online().create().website_balance(2000_u64).await?;
    let package = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "online-1")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "Please logout before purchasing a package");

    rcon.assert_sent("disconnect_user", &[&player.id.to_string()]);

    Ok(())
}

#[laravel::test]
async fn misconfigured_rewards_roll_back_the_whole_purchase(app: Application) -> laravel::Result<()> {
    let player = buyer(10_000).await?;
    let credits = credits_of(&player).await?;
    let cases = [
        (ShopItemType::Currency, "credits:50bad".to_owned(), 1),
        (ShopItemType::Currency, "credits:50.5".to_owned(), 1),
        (ShopItemType::Currency, "gold:50".to_owned(), 1),
        (ShopItemType::Furniture, "230bad".to_owned(), 1),
        (ShopItemType::Rank, "5bad".to_owned(), 1),
        (ShopItemType::Badge, " ; ".to_owned(), 1),
        (ShopItemType::Currency, format!("credits:{}", i64::MAX), 2),
    ];

    for (index, (kind, value, quantity)) in cases.into_iter().enumerate() {
        let package = ShopPackage::factory().create().stock(1_u32).await?;
        attach(&package, &ShopItem::factory().create().await?, 1).await?;
        attach(&package, &reward(kind, &value).await?, quantity).await?;

        app.post(route!(shop_purchases::store, &package)?)
            .acting_as(&player)
            .header("idempotency-key", format!("broken-{index}"))
            .json(json!({}))
            .await
            .assert_unprocessable()
            .assert_json_path("message", "This package is currently unavailable");

        assert_eq!(ShopPackage::find_or_fail(package.id).await?.stock, Some(1));
    }

    let inactive = ShopPackage::factory().create().await?;
    let disabled = ShopItem::factory().create().is_active(false).await?;
    attach(&inactive, &disabled, 1).await?;
    app.post(route!(shop_purchases::store, &inactive)?)
        .acting_as(&player)
        .header("idempotency-key", "broken-inactive")
        .json(json!({}))
        .await
        .assert_unprocessable();

    assert_eq!(balance_of(&player).await?, 10_000);
    assert_eq!(credits_of(&player).await?, credits);
    assert_eq!(User::find_or_fail(player.id).await?.rank, Some(1));
    app.assert_database_count("website_shop_purchases", 0).await;

    Ok(())
}

#[laravel::test]
async fn an_online_recipient_who_cannot_be_disconnected_is_rejected(app: Application) -> laravel::Result<()> {
    let player = User::factory().online().create().website_balance(2000_u64).await?;
    let package = starter_bundle().await?;

    app.post(route!(shop_purchases::store, &package)?)
        .acting_as(&player)
        .header("idempotency-key", "purchase-1")
        .json(json!({}))
        .await
        .assert_unprocessable()
        .assert_json_path("message", "Please logout before purchasing a package");

    assert_eq!(balance_of(&player).await?, 2000);
    app.assert_database_count("website_shop_purchases", 0).await;

    Ok(())
}

#[laravel::test]
async fn guests_cannot_read_purchase_history(app: Application) -> laravel::Result<()> {
    app.get(route!(shop_purchases::index)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_read_their_own_purchases_newest_first(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;
    let friend = buyer(0).await?;
    let package = starter_bundle().await?;
    let older = create!(ShopPurchase {
        user_id: player.id,
        website_shop_package_id: package.id,
    })
    .await?;
    let gift = create!(ShopPurchase {
        user_id: player.id,
        website_shop_package_id: package.id,
        gifted_to: friend.id,
    })
    .await?;
    create!(ShopPurchase {
        user_id: friend.id,
        website_shop_package_id: package.id,
    })
    .await?;

    app.get(route!(shop_purchases::index)?)
        .acting_as(&player)
        .await
        .assert_ok()
        .assert_json_count_at("data", 2)
        .assert_json_path("data.0.id", gift.id)
        .assert_json_path("data.0.package_id", package.id)
        .assert_json_path("data.0.package_name", "Starter Bundle")
        .assert_json_path("data.0.recipient_username", friend.username.as_str())
        .assert_json_path("data.1.id", older.id)
        .assert_json_path("data.1.recipient_username", json!(null))
        .assert_json_path_where("data.1.created_at", |created_at: String| created_at.ends_with("+00:00"))
        .assert_json_path("meta.current_page", 1)
        .assert_json_path("meta.last_page", 1)
        .assert_json_path("meta.per_page", 20)
        .assert_json_path("meta.total", 2)
        .assert_json_structure(json!({ "links": ["first", "last", "prev", "next"] }));

    Ok(())
}

#[laravel::test]
async fn guests_cannot_redeem_a_voucher(app: Application) -> laravel::Result<()> {
    app.post(route!(shop_vouchers::store)?)
        .json(json!({ "code": "WELCOME" }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_voucher_needs_a_code_of_at_most_64_characters(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;

    for code in [json!(null), json!("A".repeat(65))] {
        app.post(route!(shop_vouchers::store)?)
            .acting_as(&player)
            .json(json!({ "code": code }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["code"]);
    }

    Ok(())
}

#[laravel::test]
async fn a_voucher_credits_the_balance_only_once(app: Application) -> laravel::Result<()> {
    let player = buyer(2000).await?;
    let voucher = ShopVoucher::factory()
        .create()
        .code("WELCOME")
        .amount(5000_u64)
        .max_uses(100_u32)
        .await?;

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&player)
        .json(json!({ "code": "WELCOME" }))
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": { "credited": { "amount_minor": 5000, "currency": "USD" } } }));

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&player)
        .json(json!({ "code": "WELCOME" }))
        .await
        .assert_unprocessable()
        .assert_invalid_messages(&[("message", "You can only use each shop voucher once")]);

    assert_eq!(balance_of(&player).await?, 7000);
    assert_eq!(ShopVoucher::find_or_fail(voucher.id).await?.use_count, 1);
    app.assert_database_count("website_used_shop_vouchers", 1).await;

    Ok(())
}

#[laravel::test]
async fn unknown_expired_and_used_up_vouchers_are_rejected(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;
    ShopVoucher::factory()
        .create()
        .code("EXPIRED")
        .expires_at(laravel::now().minus(1.day()).timestamp())
        .await?;
    ShopVoucher::factory()
        .create()
        .code("USED-UP")
        .max_uses(1_u32)
        .use_count(1_u32)
        .await?;

    for code in ["UNKNOWN", "EXPIRED", "USED-UP"] {
        app.post(route!(shop_vouchers::store)?)
            .acting_as(&player)
            .json(json!({ "code": code }))
            .await
            .assert_unprocessable()
            .assert_invalid_messages(&[("message", "No active voucher with the given code was found")]);
    }

    assert_eq!(balance_of(&player).await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_last_use_of_a_voucher_expires_it(app: Application) -> laravel::Result<()> {
    let first = buyer(0).await?;
    let second = buyer(0).await?;
    let voucher = ShopVoucher::factory().create().code("ONCE").max_uses(1_u32).await?;

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&first)
        .json(json!({ "code": "ONCE" }))
        .await
        .assert_ok();

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&second)
        .json(json!({ "code": "ONCE" }))
        .await
        .assert_unprocessable();

    let voucher = ShopVoucher::find_or_fail(voucher.id).await?;
    assert_eq!(voucher.use_count, 1);
    assert!(voucher.expires_at.is_some());
    assert_eq!(balance_of(&second).await?, 0);

    Ok(())
}

#[laravel::test]
async fn voucher_redemption_is_throttled(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;

    for attempt in 1..=5 {
        app.post(route!(shop_vouchers::store)?)
            .acting_as(&player)
            .json(json!({ "code": format!("GUESS-{attempt}") }))
            .await
            .assert_unprocessable();
    }

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&player)
        .json(json!({ "code": "GUESS-6" }))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test(app = app_with_recaptcha_keys)]
async fn an_enabled_recaptcha_must_be_solved_before_a_voucher_is_redeemed(app: Application) -> laravel::Result<()> {
    let player = buyer(0).await?;
    ShopVoucher::factory().create().code("WELCOME").await?;
    enable_setting("google_recaptcha_enabled").await?;
    let http = client::fake().with("www.google.com/recaptcha/*", json!({ "success": true }));

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&player)
        .json(json!({ "code": "WELCOME" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["g-recaptcha-response"]);
    http.assert_nothing_sent();

    app.post(route!(shop_vouchers::store)?)
        .acting_as(&player)
        .json(json!({ "code": "WELCOME", "g-recaptcha-response": "solved" }))
        .await
        .assert_ok();
    http.assert_sent_count(1);

    Ok(())
}

fn app_with_recaptcha_keys() -> Application {
    app::testing::configure()
        .with_envs([
            ("GOOGLE_RECAPTCHA_SITE_KEY", "recaptcha-site-key"),
            ("GOOGLE_RECAPTCHA_SECRET_KEY", "recaptcha-secret"),
        ])
        .create()
}

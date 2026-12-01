use app::actions::paypal;
use app::http::handlers::{paypal_cancellations, paypal_checkouts, paypal_orders, paypal_returns};
use app::models::{ApiIdempotencyKey, PaypalTransaction, PaypalTransactionStatus, User};
use laravel::http::client::{self, Request};
use laravel::model::update;
use laravel::testing::prelude::*;

const TOKEN_URL: &str = "api-m.sandbox.paypal.com/v1/oauth2/token";
const ORDERS_URL: &str = "api-m.sandbox.paypal.com/v2/checkout/orders";

fn paypal_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYPAL_MODE", "sandbox"),
            ("PAYPAL_SANDBOX_CLIENT_ID", "private-paypal-client"),
            ("PAYPAL_SANDBOX_CLIENT_SECRET", "private-paypal-secret"),
            ("PAYPAL_CURRENCY", "USD"),
            ("ATOM_FRONTEND_URL", "https://frontend.example.com"),
        ])
        .create()
}

fn paypal() -> client::HttpFake {
    client::fake().with(TOKEN_URL, json!({ "access_token": "paypal-access-token" }))
}

fn created_order(id: &str) -> serde_json::Value {
    json!({
        "id": id,
        "status": "CREATED",
        "links": [
            { "rel": "self", "href": format!("https://api-m.sandbox.paypal.com/v2/checkout/orders/{id}") },
            { "rel": "approve", "href": format!("https://www.sandbox.paypal.com/checkoutnow?token={id}") },
        ],
    })
}

fn completed_order(id: &str, capture_id: &str, value: &str, currency: &str) -> serde_json::Value {
    json!({
        "id": id,
        "status": "COMPLETED",
        "purchase_units": [{
            "payments": { "captures": [{
                "id": capture_id,
                "status": "COMPLETED",
                "amount": { "value": value, "currency_code": currency },
            }] },
        }],
    })
}

async fn player(balance: u64) -> laravel::Result<User> {
    User::factory().create().website_balance(balance).await
}

async fn pending_order(user: &User, order_id: &str) -> laravel::Result<PaypalTransaction> {
    PaypalTransaction::factory()
        .create()
        .user_id(user.id)
        .transaction_id(order_id)
        .await
}

async fn balance_of(user: &User) -> laravel::Result<u64> {
    Ok(User::find_or_fail(user.id).await?.website_balance)
}

async fn order(order_id: &str) -> laravel::Result<PaypalTransaction> {
    PaypalTransaction::query()
        .filter(PaypalTransaction::transaction_id.eq(order_id))
        .first_or_fail()
        .await
}

fn return_url(order_id: &str) -> laravel::Result<String> {
    Ok(format!("{}?token={order_id}", route!(paypal_returns::show)?))
}

#[laravel::test(app = paypal_app)]
async fn guests_cannot_create_or_read_paypal_orders(app: Application) -> laravel::Result<()> {
    app.post(route!(paypal_orders::store)?)
        .header("idempotency-key", "paypal-1")
        .json(json!({ "amount": 10 }))
        .await
        .assert_unauthorized();
    app.get("/api/v1/shop/paypal/orders/ORDER-1")
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_top_up_amount_must_be_between_1_and_250(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let http = paypal();

    for amount in [json!(null), json!(0), json!(251), json!("ten")] {
        app.post(route!(paypal_orders::store)?)
            .acting_as(&user)
            .header("idempotency-key", "paypal-1")
            .json(json!({ "amount": amount }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["amount"]);
    }

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .json(json!({ "amount": 10 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["idempotency_key"]);

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_paypal_order_is_created_once_and_stored_in_minor_units(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let http = paypal().with(ORDERS_URL, created_order("API-ORDER"));

    let first = app
        .post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "paypal-1")
        .json(json!({ "amount": 10 }))
        .await;
    first.assert_created().assert_exact_json(json!({ "data": {
            "id": "API-ORDER",
            "approval_url": "https://www.sandbox.paypal.com/checkoutnow?token=API-ORDER",
            "amount_minor": 1000,
            "currency": "USD",
        } }));

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "paypal-1")
        .json(json!({ "amount": 10 }))
        .await
        .assert_created()
        .assert_exact_json(first.json());

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "paypal-1")
        .json(json!({ "amount": 20 }))
        .await
        .assert_status(409);

    http.assert_sent(|request: &Request| {
        request.url().ends_with("/v2/checkout/orders")
            && request
                .header("paypal-request-id")
                .is_some_and(|id| id.starts_with("atom-order-"))
            && request.data()["purchase_units"][0]["custom_id"]
                == request.header("paypal-request-id").unwrap_or_default()
            && request.data()["purchase_units"][0]["amount"] == json!({ "currency_code": "USD", "value": "10.00" })
            && request.data()["intent"] == "CAPTURE"
    });
    let created = http
        .sent()
        .iter()
        .filter(|request| request.url().ends_with("/v2/checkout/orders"))
        .count();
    assert_eq!(created, 1);

    let transaction = order("API-ORDER").await?;
    assert_eq!(transaction.user_id, user.id);
    assert_eq!(transaction.amount, 1000);
    assert_eq!(transaction.currency, "USD");
    assert_eq!(transaction.status, Some(PaypalTransactionStatus::Created));

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn players_read_only_their_own_paypal_orders(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let other = player(0).await?;
    pending_order(&user, "OWN-ORDER").await?;

    app.get(route!(paypal_orders::show, "OWN-ORDER")?)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "data": {
            "id": "OWN-ORDER",
            "status": "CREATED",
            "amount_minor": 1000,
            "currency": "USD",
            "credited_at": null,
        } }));

    app.get(route!(paypal_orders::show, "OWN-ORDER")?)
        .acting_as(&other)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn an_interrupted_order_retries_with_its_persisted_reference(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let http = paypal().with(
        ORDERS_URL,
        client::sequence()
            .push(client::failed_connection())
            .push(created_order("RECOVERED-ORDER")),
    );

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "interrupted-order")
        .json(json!({ "amount": 10 }))
        .await
        .assert_status(503)
        .assert_json_path("code", "integration_unavailable")
        .assert_json_path("message", "The integration could not complete this request.");

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "interrupted-order")
        .json(json!({ "amount": 10 }))
        .await
        .assert_created();

    let references: Vec<String> = http
        .sent()
        .iter()
        .filter(|request| request.url().ends_with("/v2/checkout/orders"))
        .filter_map(|request| request.header("paypal-request-id").map(str::to_owned))
        .collect();
    assert_eq!(references.len(), 2);
    assert_eq!(references[0], references[1]);
    app.assert_database_count("website_paypal_transactions", 1).await;

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn an_unresolved_order_stays_blocked_after_the_retry_window(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let http = paypal().with(
        ORDERS_URL,
        client::sequence()
            .push(client::failed_connection())
            .push(created_order("LATE-ORDER")),
    );

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "old-pending")
        .json(json!({ "amount": 10 }))
        .await
        .assert_status(503);

    app.travel(7.hours());

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "old-pending")
        .json(json!({ "amount": 10 }))
        .await
        .assert_status(409);

    let created = http
        .sent()
        .iter()
        .filter(|request| request.url().ends_with("/v2/checkout/orders"))
        .count();
    assert_eq!(created, 1);
    assert_eq!(ApiIdempotencyKey::query().count().await?, 1);
    app.assert_database_count("website_paypal_transactions", 0).await;

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn an_unsafe_approval_link_is_refused(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let _http = paypal().with(
        ORDERS_URL,
        json!({ "id": "PHISH", "links": [{ "rel": "approve", "href": "https://paypal.com.evil.example/checkout" }] }),
    );

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "paypal-1")
        .json(json!({ "amount": 10 }))
        .await
        .assert_status(503);

    app.assert_database_count("website_paypal_transactions", 0).await;

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn processing_a_top_up_redirects_to_paypal(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let http = paypal().with(ORDERS_URL, created_order("ORDER-1"));

    app.post(route!(paypal_checkouts::store)?)
        .acting_as(&user)
        .form([("amount", "10")])
        .await
        .assert_redirect_to("https://www.sandbox.paypal.com/checkoutnow?token=ORDER-1");

    http.assert_sent(|request| {
        request.url().ends_with("/v2/checkout/orders")
            && request.header("paypal-request-id").is_none()
            && request.data()["purchase_units"][0]["amount"]["value"] == "10.00"
    });
    let transaction = order("ORDER-1").await?;
    assert_eq!(transaction.amount, 1000);
    assert_eq!(transaction.user_id, user.id);

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_failed_top_up_returns_to_the_shop(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let _http = paypal().with(ORDERS_URL, client::response().status(500));

    app.post(route!(paypal_checkouts::store)?)
        .acting_as(&user)
        .form([("amount", "10")])
        .await
        .assert_redirect_to("https://frontend.example.com/shop?payment_status=failed");

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_completed_capture_credits_exact_minor_units_once(app: Application) -> laravel::Result<()> {
    let user = player(250).await?;
    pending_order(&user, "ORDER-2").await?;
    let http = paypal().with(
        "api-m.sandbox.paypal.com/v2/checkout/orders/ORDER-2/capture",
        completed_order("ORDER-2", "CAPTURE-1", "10.00", "USD"),
    );

    for _ in 0..2 {
        app.get(return_url("ORDER-2")?)
            .acting_as(&user)
            .await
            .assert_redirect_to("https://frontend.example.com/shop?order=ORDER-2&payment_status=completed")
            .assert_session_has("success", "Transaction successful");
    }

    http.assert_sent(|request| request.header("paypal-request-id") == Some("atom-capture-ORDER-2"));
    let captures = http
        .sent()
        .iter()
        .filter(|request| request.url().ends_with("/capture"))
        .count();
    assert_eq!(captures, 1);
    let transaction = order("ORDER-2").await?;
    assert_eq!(balance_of(&user).await?, 1250);
    assert_eq!(transaction.status, Some(PaypalTransactionStatus::Completed));
    assert_eq!(transaction.capture_id.as_deref(), Some("CAPTURE-1"));
    assert!(transaction.credited_at.is_some());

    app.get(route!(paypal_orders::show, "ORDER-2")?)
        .acting_as(&user)
        .await
        .assert_json_path("data.status", "COMPLETED")
        .assert_json_path_where("data.credited_at", |credited_at: String| {
            credited_at.ends_with("+00:00")
        });

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_capture_with_another_amount_or_currency_is_held_for_review(app: Application) -> laravel::Result<()> {
    let user = player(250).await?;
    pending_order(&user, "ORDER-3").await?;
    pending_order(&user, "ORDER-4").await?;
    let _http = paypal()
        .with(
            "orders/ORDER-3/capture",
            completed_order("ORDER-3", "CAPTURE-3", "9.99", "USD"),
        )
        .with("orders/ORDER-3", json!({ "id": "ORDER-3", "status": "COMPLETED" }))
        .with(
            "orders/ORDER-4/capture",
            completed_order("ORDER-4", "CAPTURE-4", "10.00", "EUR"),
        )
        .with("orders/ORDER-4", json!({ "id": "ORDER-4", "status": "COMPLETED" }));

    for order_id in ["ORDER-3", "ORDER-4"] {
        app.get(return_url(order_id)?)
            .acting_as(&user)
            .await
            .assert_redirect_to(format!(
                "https://frontend.example.com/shop?order={order_id}&payment_status=pending"
            ));

        let transaction = order(order_id).await?;
        assert_eq!(transaction.status, Some(PaypalTransactionStatus::Review));
        assert!(transaction.credited_at.is_none());
    }

    assert_eq!(balance_of(&user).await?, 250);

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn one_capture_cannot_credit_two_orders(app: Application) -> laravel::Result<()> {
    let first = player(0).await?;
    let second = player(0).await?;
    pending_order(&first, "ORDER-9").await?;
    pending_order(&second, "ORDER-10").await?;
    let _http = paypal()
        .with(
            "orders/ORDER-9/capture",
            completed_order("ORDER-9", "CAPTURE-SHARED", "10.00", "USD"),
        )
        .with(
            "orders/ORDER-10/capture",
            completed_order("ORDER-10", "CAPTURE-SHARED", "10.00", "USD"),
        )
        .with("orders/ORDER-10", json!({ "id": "ORDER-10", "status": "COMPLETED" }));

    app.get(return_url("ORDER-9")?)
        .acting_as(&first)
        .await
        .assert_redirect_to("https://frontend.example.com/shop?order=ORDER-9&payment_status=completed");
    app.get(return_url("ORDER-10")?)
        .acting_as(&second)
        .await
        .assert_redirect_to("https://frontend.example.com/shop?order=ORDER-10&payment_status=pending");

    assert_eq!(balance_of(&first).await?, 1000);
    assert_eq!(balance_of(&second).await?, 0);
    assert_eq!(order("ORDER-10").await?.status, Some(PaypalTransactionStatus::Review));

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_capture_id_claimed_by_another_order_holds_the_order_for_review(_app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    pending_order(&user, "ORDER-RACE-1").await?;
    let mut competitor = pending_order(&player(0).await?, "ORDER-RACE-2").await?;
    update!(competitor {
        capture_id: Some("CAPTURE-RACED".to_owned())
    })
    .await?;

    let credited = paypal::apply_completed_capture(
        "ORDER-RACE-1",
        &json!({ "id": "CAPTURE-RACED", "status": "COMPLETED", "amount": { "value": "10.00", "currency_code": "USD" } }),
    )
    .await?;

    let victim = order("ORDER-RACE-1").await?;
    assert!(!credited);
    assert_eq!(balance_of(&user).await?, 0);
    assert_eq!(victim.status, Some(PaypalTransactionStatus::Review));
    assert_eq!(victim.capture_id, None);
    assert_eq!(
        victim.description.as_deref(),
        Some("Capture ID was already assigned to another order.")
    );

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn an_unknown_return_token_never_reaches_paypal(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let owner = player(0).await?;
    pending_order(&owner, "OTHER-ORDER").await?;
    let http = paypal();

    for order_id in ["UNKNOWN", "OTHER-ORDER"] {
        app.get(return_url(order_id)?)
            .acting_as(&user)
            .await
            .assert_redirect_to("https://frontend.example.com/shop?payment_status=failed");
    }

    http.assert_nothing_sent();
    assert_eq!(balance_of(&owner).await?, 0);

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_failed_capture_leaves_the_order_pending(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    pending_order(&user, "ORDER-DOWN").await?;
    let _http = client::fake().with(TOKEN_URL, client::failed_connection());

    app.get(return_url("ORDER-DOWN")?)
        .acting_as(&user)
        .await
        .assert_redirect_to("https://frontend.example.com/shop?order=ORDER-DOWN&payment_status=pending");

    assert_eq!(
        order("ORDER-DOWN").await?.status,
        Some(PaypalTransactionStatus::Created)
    );
    assert_eq!(balance_of(&user).await?, 0);

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn a_legacy_pending_order_learns_its_amount_from_paypal(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    PaypalTransaction::factory()
        .create()
        .user_id(user.id)
        .transaction_id("ORDER-8")
        .amount(0_u64)
        .status(PaypalTransactionStatus::LegacyCreated)
        .await?;
    let _http = paypal()
        .with("orders/ORDER-8/capture", completed_order("ORDER-8", "CAPTURE-8", "10.00", "USD"))
        .with(
            "orders/ORDER-8",
            json!({ "id": "ORDER-8", "status": "APPROVED", "purchase_units": [{ "amount": { "value": "10.00", "currency_code": "USD" } }] }),
        );

    app.get(return_url("ORDER-8")?)
        .acting_as(&user)
        .await
        .assert_redirect_to("https://frontend.example.com/shop?order=ORDER-8&payment_status=completed");

    let transaction = order("ORDER-8").await?;
    assert_eq!(transaction.amount, 1000);
    assert_eq!(transaction.capture_id.as_deref(), Some("CAPTURE-8"));
    assert_eq!(balance_of(&user).await?, 1000);

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn cancelling_marks_only_the_players_own_order(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let owner = player(0).await?;
    pending_order(&user, "OWN-ORDER").await?;
    pending_order(&owner, "OTHER-ORDER").await?;
    let url = route!(paypal_cancellations::show)?;

    app.get(format!("{url}?token=OWN-ORDER"))
        .acting_as(&user)
        .await
        .assert_redirect_to("https://frontend.example.com/shop?order=OWN-ORDER&payment_status=cancelled");
    app.get(format!("{url}?token=OTHER-ORDER"))
        .acting_as(&user)
        .await
        .assert_redirect_to("https://frontend.example.com/shop?payment_status=cancelled");

    assert_eq!(
        order("OWN-ORDER").await?.status,
        Some(PaypalTransactionStatus::Cancelled)
    );
    assert_eq!(
        order("OTHER-ORDER").await?.status,
        Some(PaypalTransactionStatus::Created)
    );

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn reconciliation_captures_an_approved_order_the_buyer_never_returned_from(
    app: Application,
) -> laravel::Result<()> {
    let user = player(0).await?;
    pending_order(&user, "ORDER-7").await?;
    let _http = paypal()
        .with(
            "orders/ORDER-7/capture",
            completed_order("ORDER-7", "CAPTURE-7", "10.00", "USD"),
        )
        .with("orders/ORDER-7", json!({ "id": "ORDER-7", "status": "APPROVED" }));

    app.command("paypal:reconcile")
        .await
        .assert_successful()
        .assert_error_output_contains("Inspected 1 pending PayPal order(s); 0 failed.");

    let transaction = order("ORDER-7").await?;
    assert_eq!(balance_of(&user).await?, 1000);
    assert_eq!(transaction.capture_id.as_deref(), Some("CAPTURE-7"));
    assert!(transaction.last_reconciled_at.is_some());

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn reconciliation_rotates_past_abandoned_orders(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let mut oldest = pending_order(&user, "ORDER-ABANDONED-1").await?;
    update!(oldest {
        created_at: laravel::now().minus(1.minute()).timestamp()
    })
    .await?;
    pending_order(&user, "ORDER-ABANDONED-2").await?;
    let _http = paypal()
        .with(
            "orders/ORDER-ABANDONED-1",
            json!({ "id": "ORDER-ABANDONED-1", "status": "CREATED" }),
        )
        .with(
            "orders/ORDER-ABANDONED-2",
            json!({ "id": "ORDER-ABANDONED-2", "status": "CREATED" }),
        );

    app.command("paypal:reconcile --limit=1").await.assert_successful();

    assert!(order("ORDER-ABANDONED-1").await?.last_reconciled_at.is_some());
    assert!(order("ORDER-ABANDONED-2").await?.last_reconciled_at.is_none());

    app.command("paypal:reconcile --limit=1").await.assert_successful();

    assert!(order("ORDER-ABANDONED-2").await?.last_reconciled_at.is_some());

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn reconciliation_marks_voided_orders_and_skips_settled_ones(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    pending_order(&user, "ORDER-VOIDED").await?;
    let mut reviewed = pending_order(&user, "ORDER-REVIEW").await?;
    update!(reviewed {
        status: Some(PaypalTransactionStatus::Review)
    })
    .await?;
    let http = paypal().with(
        "orders/ORDER-VOIDED",
        json!({ "id": "ORDER-VOIDED", "status": "VOIDED" }),
    );

    app.command("paypal:reconcile").await.assert_successful();

    assert_eq!(
        order("ORDER-VOIDED").await?.status,
        Some(PaypalTransactionStatus::Voided)
    );
    http.assert_not_sent(|request| request.url().contains("ORDER-REVIEW"));

    Ok(())
}

#[laravel::test(app = paypal_app)]
async fn reconciliation_reports_failures_with_a_failing_exit_code(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    pending_order(&user, "ORDER-DOWN").await?;
    let _http = client::fake().with(TOKEN_URL, client::failed_connection());

    app.command("paypal:reconcile")
        .await
        .assert_failed()
        .assert_error_output_contains("Inspected 1 pending PayPal order(s); 1 failed.");

    assert!(order("ORDER-DOWN").await?.last_reconciled_at.is_some());

    Ok(())
}

#[laravel::test]
async fn an_unconfigured_paypal_never_creates_orders(app: Application) -> laravel::Result<()> {
    let user = player(0).await?;
    let http = client::fake();

    app.post(route!(paypal_orders::store)?)
        .acting_as(&user)
        .header("idempotency-key", "paypal-1")
        .json(json!({ "amount": 10 }))
        .await
        .assert_status(503);

    http.assert_nothing_sent();

    Ok(())
}

use app::http::handlers::client_launches;
use app::models::{IpBlacklist, IpWhitelist, User};
use laravel::cache::{CacheManager, MemoryStore};
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const VISITOR: [u8; 4] = [203, 0, 113, 7];

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .upsert(values! { key: key, value: value, comment: "" }, ["key"], ["value"])
        .await?;

    app::models::Settings::forget().await?;

    Ok(())
}

#[derive(db::FromRow)]
struct Ticket {
    auth_ticket: Option<String>,
    auth_ticket_expires_at: Option<String>,
    auth_ticket_exchanged: bool,
    auth_ticket_session: Option<String>,
    ip_last: Option<String>,
}

async fn ticket(user: &User) -> laravel::Result<Ticket> {
    Ok(db::table("users")
        .select(["auth_ticket", "auth_ticket_session", "ip_last", "auth_ticket_exchanged"])
        .add_select((db::raw!(
            "CAST(auth_ticket_expires_at AS CHAR) AS auth_ticket_expires_at"
        ),))
        .filter(col("id").eq(user.id))
        .first()
        .await?
        .unwrap())
}

fn with_vote_site() -> Application {
    with_vote_site_name("atom-hotel")
}

fn with_vote_site_name(name: &str) -> Application {
    app::testing::configure()
        .with_env("VOTE_SITE_ENABLED", "true")
        .with_env("VOTE_SITE_NAME", name)
        .with_env("FINDRETROS_NAME", "")
        .create()
}

fn with_example_vote_name() -> Application {
    with_vote_site_name("Example")
}

fn without_vote_site_name() -> Application {
    with_vote_site_name("")
}

fn with_old_vote_names() -> Application {
    app::testing::configure()
        .with_env("VOTE_SITE_ENABLED", "")
        .with_env("VOTE_SITE_NAME", "")
        .with_env("FINDRETROS_ENABLED", "true")
        .with_env("FINDRETROS_NAME", "Old Hotel")
        .create()
}

fn with_both_vote_names() -> Application {
    app::testing::configure()
        .with_env("VOTE_SITE_ENABLED", "true")
        .with_env("VOTE_SITE_NAME", "New Hotel")
        .with_env("FINDRETROS_ENABLED", "false")
        .with_env("FINDRETROS_NAME", "Old Hotel")
        .create()
}

fn with_example_and_old_vote_names() -> Application {
    app::testing::configure()
        .with_env("VOTE_SITE_ENABLED", "true")
        .with_env("VOTE_SITE_NAME", "Example")
        .with_env("FINDRETROS_NAME", "Old Hotel")
        .create()
}

fn with_new_vote_check_off() -> Application {
    app::testing::configure()
        .with_env("VOTE_SITE_ENABLED", "false")
        .with_env("FINDRETROS_ENABLED", "true")
        .with_env("FINDRETROS_NAME", "Old Hotel")
        .create()
}

fn with_spaced_name() -> Application {
    with_vote_site_name("Atom Hotel")
}

fn with_air() -> Application {
    app::testing::configure()
        .with_env("AIR_CLIENT_ENABLED", "true")
        .with_env("APP_URL", "https://hotel.example")
        .create()
}

fn with_flash() -> Application {
    app::testing::configure()
        .with_env("FLASH_CLIENT_ENABLED", "true")
        .with_env("SWF_BASE_PATH", "https://swf.example/gamedata/")
        .with_env("PRODUCTION_FOLDER", "PRODUCTION-1")
        .with_env("EXTERNAL_TEXTS", "external_texts.txt")
        .with_env("EMULATOR_IP", "game.example")
        .with_env("EMULATOR_PORT", "30000")
        .create()
}

#[laravel::test]
async fn guests_cannot_launch_the_client(app: Application) -> laravel::Result<()> {
    app.post(route!(client_launches::store)?)
        .json(json!({}))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn launching_nitro_issues_a_private_single_use_ticket(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let player = User::factory().create().await?;
    db::table("users")
        .filter(col("id").eq(player.id))
        .update(values! { auth_ticket_exchanged: true, auth_ticket_session: "abc" })
        .await?;

    let response = app
        .post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({ "client": "nitro" }))
        .await;
    response
        .assert_ok()
        .assert_header("cache-control", "no-store, private")
        .assert_json_path("data.client", "nitro");

    let sso = response.json()["data"]["sso"].as_str().unwrap().to_owned();
    assert_eq!(sso.len(), 43);
    assert!(sso.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    response.assert_json_path(
        "data.url",
        format!("http://localhost:8000/client/html5/nitro-client/index.html?sso={sso}"),
    );

    let stored = ticket(&player).await?;
    let expires = laravel::now().plus(300.seconds()).format("%Y-%m-%d %H:%M:%S%.6f");
    assert_eq!(stored.auth_ticket.as_deref(), Some(sso.as_str()));
    assert_eq!(stored.auth_ticket_expires_at, Some(expires.to_string()));
    assert!(!stored.auth_ticket_exchanged);
    assert_eq!(stored.auth_ticket_session, None);
    assert_eq!(stored.ip_last.as_deref(), Some("127.0.0.1"));

    let second = app
        .post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await;
    second.assert_ok().assert_json_path("data.client", "nitro");
    assert_ne!(second.json()["data"]["sso"].as_str().unwrap(), sso);

    Ok(())
}

#[laravel::test]
async fn the_nitro_path_setting_wins_over_the_environment(app: Application) -> laravel::Result<()> {
    set_setting("nitro_path", "https://nitro.example/client/").await?;
    let player = User::factory().create().await?;

    let response = app
        .post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({ "client": "nitro" }))
        .await;

    let sso = response.json()["data"]["sso"].as_str().unwrap().to_owned();
    response.assert_json_path("data.url", format!("https://nitro.example/client/index.html?sso={sso}"));

    Ok(())
}

#[laravel::test]
async fn an_unknown_client_is_rejected(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({ "client": "shockwave" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["client"]);

    assert_eq!(ticket(&player).await?.auth_ticket, None);

    Ok(())
}

#[laravel::test]
async fn disabled_air_and_flash_clients_are_not_found(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for client in ["air", "flash"] {
        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .json(json!({ "client": client }))
            .await
            .assert_not_found();
    }

    assert_eq!(ticket(&player).await?.auth_ticket, None);

    Ok(())
}

#[laravel::test(app = with_air)]
async fn air_hands_the_ticket_to_a_launcher_link(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    let response = app
        .post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({ "client": "air" }))
        .await;
    response.assert_ok().assert_header("cache-control", "no-store, private");

    let sso = response.json()["data"]["sso"].as_str().unwrap().to_owned();
    response.assert_exact_json(json!({ "data": {
        "client": "air",
        "sso": sso,
        "url": format!("habbo://hab?server=hotel.example&token={sso}"),
    } }));

    Ok(())
}

#[laravel::test(app = with_flash)]
async fn flash_gets_the_game_server_and_its_files(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    let response = app
        .post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({ "client": "flash" }))
        .await;
    response
        .assert_ok()
        .assert_json_path("data.client", "flash")
        .assert_json_path("data.url", "https://swf.example/gamedata/PRODUCTION-1/Habbo.swf")
        .assert_json_path("data.host", "game.example")
        .assert_json_path("data.port", 30000)
        .assert_json_path("data.external_texts", "https://swf.example/gamedata/external_texts.txt")
        .assert_json_path("data.external_furnidata", "https://swf.example/gamedata/");

    Ok(())
}

#[laravel::test]
async fn launches_are_throttled(app: Application) -> laravel::Result<()> {
    let player = User::factory().create().await?;

    for _ in 0..10 {
        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_ok();
    }

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn players_who_have_not_voted_are_sent_to_vote(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({ "client": "nitro" }))
        .await
        .assert_forbidden()
        .assert_exact_json(json!({
            "code": "vote_required",
            "message": "Please vote before entering the hotel.",
            "vote_url": "https://findretros.com/servers/atom-hotel/vote?minimal=1&return=1",
        }));

    http.assert_sent(|request| {
        request.url() == "https://findretros.com/legacy/validate?user=atom-hotel&ip=203.0.113.7"
            && request.has_header("accept", "text/plain")
    });
    assert_eq!(ticket(&player).await?.auth_ticket, None);

    Ok(())
}

#[laravel::test]
async fn a_new_install_votes_on_findretros(_app: Application) -> laravel::Result<()> {
    let site: Option<String> = db::table("website_settings")
        .filter(col("key").eq("vote_site"))
        .value("value")
        .await?;

    assert_eq!(site.as_deref(), Some("findretros"));

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn hotels_can_send_players_to_vote_on_habboretros(app: Application) -> laravel::Result<()> {
    set_setting("vote_site", "habboretros").await?;
    let http = client::fake().with("habboretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({ "client": "nitro" }))
        .await
        .assert_forbidden()
        .assert_exact_json(json!({
            "code": "vote_required",
            "message": "Please vote before entering the hotel.",
            "vote_url": "https://habboretros.com/servers/atom-hotel/vote?minimal=1&return=1",
        }));

    http.assert_sent(|request| {
        request.url() == "https://habboretros.com/legacy/validate?user=atom-hotel&ip=203.0.113.7"
            && request.has_header("accept", "text/plain")
    });

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn players_who_voted_on_habboretros_enter_the_hotel(app: Application) -> laravel::Result<()> {
    set_setting("vote_site", "habboretros").await?;
    let http = client::fake().with("habboretros.com/legacy/validate*", "2");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn a_missing_or_unknown_vote_site_falls_back_to_findretros(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    for site in [None, Some("otherretros")] {
        match site {
            Some(site) => set_setting("vote_site", site).await?,
            None => {
                db::table("website_settings")
                    .filter(col("key").eq("vote_site"))
                    .delete()
                    .await?;
                app::models::Settings::forget().await?;
            }
        }

        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .with_ip(VISITOR)
            .json(json!({}))
            .await
            .assert_forbidden()
            .assert_json_path(
                "vote_url",
                "https://findretros.com/servers/atom-hotel/vote?minimal=1&return=1",
            );
    }

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn a_vote_on_one_site_does_not_count_after_the_hotel_switches(app: Application) -> laravel::Result<()> {
    set_setting("vote_site", "findretros").await?;
    let _http = client::fake()
        .with("findretros.com/legacy/validate*", "2")
        .with("habboretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_ok();

    set_setting("vote_site", "habboretros").await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn players_enter_but_are_checked_again_after_an_unknown_answer(app: Application) -> laravel::Result<()> {
    for answer in ["1", "<html>maintenance</html>"] {
        let http = client::fake().with("findretros.com/legacy/validate*", answer);
        let player = User::factory().create().await?;

        for _ in 0..2 {
            app.post(route!(client_launches::store)?)
                .acting_as(&player)
                .with_ip(VISITOR)
                .json(json!({}))
                .await
                .assert_ok();
        }

        http.assert_sent_count(2);
    }

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn a_vote_is_remembered_for_half_an_hour(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/legacy/validate*", " 2\n");
    let player = User::factory().create().await?;

    for _ in 0..2 {
        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .with_ip(VISITOR)
            .json(json!({}))
            .await
            .assert_ok();
    }

    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn the_vote_check_lets_players_in_when_findretros_is_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/*", client::failed_connection());
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn local_requests_skip_the_vote_check(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/*", "0");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn a_novote_value_does_not_skip_the_vote(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;
    let launch = route!(client_launches::store)?;

    for (url, body) in [
        (format!("{launch}?novote"), json!({ "client": "nitro" })),
        (format!("{launch}?novote=1"), json!({ "client": "nitro" })),
        (launch.to_string(), json!({ "client": "nitro", "novote": 1 })),
    ] {
        app.post(url)
            .acting_as(&player)
            .with_ip(VISITOR)
            .json(body)
            .await
            .assert_forbidden()
            .assert_json_path("code", "vote_required");
    }

    Ok(())
}

#[laravel::test]
async fn a_vote_for_one_server_name_does_not_count_after_the_name_changes() -> laravel::Result<()> {
    let votes = MemoryStore::default();

    for (name, answer, status) in [
        ("old-hotel", "2", StatusCode::OK),
        ("new-hotel", "3", StatusCode::FORBIDDEN),
    ] {
        let app = with_vote_site_name(name);
        app.resolve::<CacheManager>().await.add_store("memory", votes.clone());

        app.scope(async || {
            let http = client::fake().with("findretros.com/legacy/validate*", answer);
            let player = User::factory().create().await?;

            app.post(route!(client_launches::store)?)
                .acting_as(&player)
                .with_ip(VISITOR)
                .json(json!({}))
                .await
                .assert_status(status);
            http.assert_sent_count(1);

            Ok::<_, laravel::Error>(())
        })
        .await?;
    }

    Ok(())
}

async fn assert_players_enter_without_a_server_name(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/*", "3");
    let player = User::factory().create().await?;

    for _ in 0..2 {
        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .with_ip(VISITOR)
            .json(json!({}))
            .await
            .assert_ok();
    }

    http.assert_nothing_sent();
    assert!(laravel::cache::has("vote-site-name-missing").await?);

    Ok(())
}

#[laravel::test(app = without_vote_site_name)]
async fn players_enter_the_hotel_when_no_server_name_is_set(app: Application) -> laravel::Result<()> {
    assert_players_enter_without_a_server_name(app).await
}

#[laravel::test(app = with_example_vote_name)]
async fn the_example_name_is_not_a_server_name(app: Application) -> laravel::Result<()> {
    assert_players_enter_without_a_server_name(app).await
}

#[laravel::test(app = with_example_and_old_vote_names)]
async fn an_old_server_name_wins_over_the_example_name(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path(
            "vote_url",
            "https://findretros.com/servers/Old%20Hotel/vote?minimal=1&return=1",
        );

    Ok(())
}

#[laravel::test(app = with_new_vote_check_off)]
async fn a_new_false_wins_over_an_old_true(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn the_vote_check_lets_players_in_when_findretros_returns_an_error(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/*", 503);
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = with_spaced_name)]
async fn a_server_name_with_a_space_is_encoded_as_percent_20(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path(
            "vote_url",
            "https://findretros.com/servers/Atom%20Hotel/vote?minimal=1&return=1",
        );

    http.assert_sent(|request| request.url().contains("user=Atom%20Hotel&"));

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn an_ipv6_player_address_is_passed_to_the_check(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/legacy/validate*", "2");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip("2001:db8::7".parse::<std::net::IpAddr>().unwrap())
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_sent(|request| {
        let url = request.url();

        url.contains("ip=2001:db8::7") || url.contains("ip=2001%3Adb8%3A%3A7")
    });

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn the_ipv6_loopback_address_skips_the_vote_check(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("findretros.com/*", "0");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip("::1".parse::<std::net::IpAddr>().unwrap())
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn the_vote_site_setting_ignores_case_and_spaces(app: Application) -> laravel::Result<()> {
    set_setting("vote_site", " HabboRetros ").await?;
    let http = client::fake().with("habboretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path(
            "vote_url",
            "https://habboretros.com/servers/atom-hotel/vote?minimal=1&return=1",
        );

    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_vote_site)]
async fn an_unknown_vote_site_is_reported_for_ten_minutes(app: Application) -> laravel::Result<()> {
    set_setting("vote_site", "otherretros").await?;
    let _http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    for _ in 0..2 {
        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .with_ip(VISITOR)
            .json(json!({}))
            .await
            .assert_forbidden();
    }

    assert!(laravel::cache::has("website-setting-refused:vote_site").await?);

    Ok(())
}

#[laravel::test(app = with_old_vote_names)]
async fn the_old_findretros_environment_names_still_work(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path(
            "vote_url",
            "https://findretros.com/servers/Old%20Hotel/vote?minimal=1&return=1",
        );

    Ok(())
}

#[laravel::test(app = with_both_vote_names)]
async fn the_new_vote_environment_names_win_over_the_old_ones(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("findretros.com/legacy/validate*", "3");
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path(
            "vote_url",
            "https://findretros.com/servers/New%20Hotel/vote?minimal=1&return=1",
        );

    Ok(())
}

async fn vpn_checks() -> laravel::Result<()> {
    set_setting("ipdata_api_key", "testing-key").await
}

fn reputation(threat: serde_json::Value) -> serde_json::Value {
    json!({ "ip": "127.0.0.1", "asn": { "asn": "AS64500" }, "threat": threat })
}

#[laravel::test]
async fn a_flagged_ip_is_blacklisted_and_restricted(app: Application) -> laravel::Result<()> {
    vpn_checks().await?;
    let http = client::fake().with("api.ipdata.co/*", reputation(json!({ "is_known_attacker": true })));
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_exact_json(json!({
            "code": "ip_restricted",
            "message": "Your IP has been restricted - If you think this is a mistake, you can contact us on our Discord.",
        }));

    http.assert_sent(|request| request.url() == "https://api.ipdata.co/127.0.0.1?api-key=testing-key");
    app.assert_database_has(
        "website_ip_blacklist",
        json!({ "ip_address": "127.0.0.1", "asn": null }),
    )
    .await;
    assert_eq!(ticket(&player).await?.auth_ticket, None);

    Ok(())
}

#[laravel::test]
async fn the_ip_reputation_is_cached_across_launches(app: Application) -> laravel::Result<()> {
    vpn_checks().await?;
    let http = client::fake().with(
        "api.ipdata.co/*",
        reputation(json!({ "is_known_attacker": false, "is_datacenter": true, "is_tor": true })),
    );
    let player = User::factory().create().await?;

    for _ in 0..2 {
        app.post(route!(client_launches::store)?)
            .acting_as(&player)
            .json(json!({}))
            .await
            .assert_ok();
    }

    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test]
async fn a_failed_lookup_fails_open_only_briefly(app: Application) -> laravel::Result<()> {
    vpn_checks().await?;
    let _http = client::fake().with(
        "api.ipdata.co/*",
        client::sequence()
            .push(client::failed_connection())
            .push(client::failed_connection())
            .push(client::failed_connection())
            .when_empty(reputation(json!({ "is_known_attacker": true }))),
    );
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok();

    app.travel(2.minutes());

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "ip_restricted");

    Ok(())
}

#[laravel::test]
async fn listed_asns_decide_before_the_threat_flags(app: Application) -> laravel::Result<()> {
    vpn_checks().await?;
    let player = User::factory().create().await?;

    let whitelisted = create!(IpWhitelist {
        ip_address: "198.51.100.1",
        asn: Some("AS64500".to_owned()),
        whitelist_asn: true
    })
    .await?;
    let _http = client::fake().with("api.ipdata.co/*", reputation(json!({ "is_threat": true })));
    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok();

    whitelisted.delete().await?;
    create!(IpBlacklist {
        ip_address: "198.51.100.2",
        asn: Some("AS64500".to_owned()),
        blacklist_asn: true
    })
    .await?;
    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn listed_ips_and_trusted_players_skip_the_lookup(app: Application) -> laravel::Result<()> {
    vpn_checks().await?;
    let http = client::fake().with("api.ipdata.co/*", reputation(json!({ "is_known_attacker": true })));
    let player = User::factory().create().await?;
    create!(IpBlacklist {
        ip_address: "203.0.113.7"
    })
    .await?;
    create!(IpWhitelist {
        ip_address: "127.0.0.1"
    })
    .await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .with_ip(VISITOR)
        .json(json!({}))
        .await
        .assert_forbidden()
        .assert_json_path("code", "ip_restricted");
    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok();

    db::table("website_permissions")
        .insert(values! { permission: "bypass_vpn", min_rank: "5" })
        .await?;
    app::support::permissions::forget().await?;
    let staff = User::factory().ranked(5).create().await?;
    app.post(route!(client_launches::store)?)
        .acting_as(&staff)
        .with_ip([198, 51, 100, 9])
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_disabled_vpn_check_sends_nothing(app: Application) -> laravel::Result<()> {
    vpn_checks().await?;
    set_setting("vpn_block_enabled", "0").await?;
    let http = client::fake().with("api.ipdata.co/*", reputation(json!({ "is_known_attacker": true })));
    let player = User::factory().create().await?;

    app.post(route!(client_launches::store)?)
        .acting_as(&player)
        .json(json!({}))
        .await
        .assert_ok();

    http.assert_nothing_sent();

    Ok(())
}

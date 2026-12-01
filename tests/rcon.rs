use std::time::Duration;

use app::config::rcon::RconConfig;
use app::models::User;
use app::services::rcon::{self, Currency, RconClient, RconError};
use laravel::db::{self, values};
use laravel::testing::prelude::*;
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

enum Reply {
    Json(Value),
    Raw(&'static [u8]),
    Silence,
}

async fn emulator(replies: Vec<Reply>) -> (u16, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = tokio::spawn(async move {
        let mut requests = Vec::new();

        for reply in replies {
            let (socket, _) = listener.accept().await.unwrap();
            let (reader, mut writer) = socket.into_split();
            let mut line = String::new();
            BufReader::new(reader).read_line(&mut line).await.unwrap();
            requests.push(line);

            match reply {
                Reply::Json(value) => {
                    let frame = format!("{value}\n").into_bytes();
                    let (first, second) = frame.split_at(frame.len() / 2);
                    writer.write_all(first).await.unwrap();
                    writer.flush().await.unwrap();
                    tokio::time::sleep(Duration::from_millis(10)).await;
                    writer.write_all(second).await.unwrap();
                }
                Reply::Raw(bytes) => writer.write_all(bytes).await.unwrap(),
                Reply::Silence => tokio::time::sleep(Duration::from_millis(600)).await,
            }
        }

        requests
    });

    (port, server)
}

fn ok() -> Reply {
    Reply::Json(json!({ "status": 0, "message": "OK" }))
}

async fn point_settings_at(port: u16) -> laravel::Result<()> {
    set_setting("rcon_ip", "127.0.0.1").await?;
    set_setting("rcon_port", &port.to_string()).await
}

async fn set_setting(key: &str, value: &str) -> laravel::Result<()> {
    db::table("website_settings")
        .upsert(values! { key: key, value: value, comment: "" }, ["key"], ["value"])
        .await?;

    Ok(())
}

fn use_real_client(app: &Application) {
    app.swap(RconClient::plus(laravel::config().section::<RconConfig>().clone()));
}

async fn closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();

    listener.local_addr().unwrap().port()
}

fn decoded(requests: &[String]) -> Vec<Value> {
    requests
        .iter()
        .map(|request| serde_json::from_str(request).unwrap())
        .collect()
}

fn rcon_error(error: &laravel::Error) -> String {
    error
        .downcast_ref::<RconError>()
        .unwrap_or_else(|| panic!("expected an RCON error, got {error}"))
        .to_string()
}

fn short_read_timeout() -> Application {
    app::testing::configure().with_env("RCON_READ_TIMEOUT", "0.2").create()
}

fn configured_by_env() -> Application {
    app::testing::configure()
        .with_env("RCON_HOST", "127.0.0.1")
        .with_env("RCON_PORT", "1")
        .create()
}

#[laravel::test]
async fn commands_are_sent_as_newline_framed_json_and_read_split_replies(app: Application) -> laravel::Result<()> {
    let (port, server) = emulator((0..10).map(|_| ok()).collect()).await;
    point_settings_at(port).await?;
    use_real_client(&app);

    rcon::give_currency(42, Currency::Credits, 10).await?;
    rcon::give_currency(42, Currency::Duckets, -2).await?;
    rcon::give_currency(42, Currency::Diamonds, 3).await?;
    rcon::give_currency(42, Currency::Points, 4).await?;
    rcon::give_badge(42, "ADM").await?;
    rcon::reload_motto(42, "persisted first").await?;
    rcon::reload_rank(42, 7).await?;
    rcon::reload_filter().await?;
    rcon::reload_catalog().await?;
    rcon::alert_user(42, "Maintenance soon").await?;

    let requests = server.await.unwrap();
    assert!(requests.iter().all(|request| request.ends_with('\n')));
    assert_eq!(
        decoded(&requests),
        [
            json!({ "command": "give_user_currency", "parameters": ["42", "credits", "10"] }),
            json!({ "command": "take_user_currency", "parameters": ["42", "duckets", "2"] }),
            json!({ "command": "give_user_currency", "parameters": ["42", "diamonds", "3"] }),
            json!({ "command": "give_user_currency", "parameters": ["42", "gotw", "4"] }),
            json!({ "command": "give_user_badge", "parameters": ["42", "ADM"] }),
            json!({ "command": "reload_user_motto", "parameters": ["42"] }),
            json!({ "command": "reload_user_rank", "parameters": ["42"] }),
            json!({ "command": "reload_filter", "parameters": [] }),
            json!({ "command": "reload_catalog", "parameters": [] }),
            json!({ "command": "alert_user", "parameters": ["42", "Maintenance soon"] }),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn the_wire_format_escapes_text_like_php(app: Application) -> laravel::Result<()> {
    let (port, server) = emulator(vec![ok()]).await;
    point_settings_at(port).await?;
    use_real_client(&app);

    rcon::alert_user(7, "héllo/ü 😀").await?;

    let requests = server.await.unwrap();
    assert_eq!(
        requests[0],
        "{\"command\":\"alert_user\",\"parameters\":[\"7\",\"h\\u00e9llo\\/\\u00fc \\ud83d\\ude00\"]}\n"
    );

    Ok(())
}

#[laravel::test]
async fn a_zero_currency_change_sends_nothing(app: Application) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake());

    rcon::give_currency(42, Currency::Credits, 0).await?;

    rcon.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_rejected_command_fails_with_the_emulator_message(app: Application) -> laravel::Result<()> {
    let (port, server) = emulator(vec![Reply::Json(json!({ "status": 1, "message": "offline" }))]).await;
    point_settings_at(port).await?;
    use_real_client(&app);

    let error = rcon::disconnect_user(42).await.unwrap_err();

    assert_eq!(
        rcon_error(&error),
        "Plus RCON command 'disconnect_user' was rejected: offline"
    );
    assert_eq!(error.status(), 503);
    server.await.unwrap();

    Ok(())
}

#[laravel::test]
async fn an_offline_emulator_fails_the_command(app: Application) -> laravel::Result<()> {
    point_settings_at(closed_port().await).await?;
    use_real_client(&app);

    let error = rcon::give_badge(42, "ADM").await.unwrap_err();

    assert!(rcon_error(&error).starts_with("Unable to connect to RCON"));
    assert!(!rcon::is_connected().await);

    Ok(())
}

#[laravel::test]
async fn a_live_emulator_counts_as_connected(app: Application) -> laravel::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    point_settings_at(listener.local_addr().unwrap().port()).await?;
    use_real_client(&app);

    assert!(rcon::is_connected().await);

    Ok(())
}

#[laravel::test]
async fn a_request_over_the_frame_limit_fails_before_connecting(app: Application) -> laravel::Result<()> {
    point_settings_at(closed_port().await).await?;
    use_real_client(&app);

    let error = rcon::alert_user(42, &"a".repeat(4096)).await.unwrap_err();

    assert_eq!(
        rcon_error(&error),
        "Plus RCON command 'alert_user' exceeds the maximum request size"
    );

    Ok(())
}

#[laravel::test]
async fn unsupported_commands_fail_before_connecting(app: Application) -> laravel::Result<()> {
    point_settings_at(closed_port().await).await?;
    use_real_client(&app);

    let error = rcon::send_command("shutdown", Vec::new()).await.unwrap_err();

    assert_eq!(rcon_error(&error), "Plus RCON command 'shutdown' is not supported");

    Ok(())
}

#[laravel::test]
async fn a_reply_with_two_frames_is_rejected(app: Application) -> laravel::Result<()> {
    let reply = b"{\"status\":0,\"message\":\"OK\"}\n{\"status\":0,\"message\":\"OK\"}\n";
    let (port, server) = emulator(vec![Reply::Raw(reply)]).await;
    point_settings_at(port).await?;
    use_real_client(&app);

    let error = rcon::reload_catalog().await.unwrap_err();

    assert_eq!(
        rcon_error(&error),
        "Plus RCON command 'reload_catalog' returned more than one response frame"
    );
    server.await.unwrap();

    Ok(())
}

#[laravel::test]
async fn invalid_replies_are_rejected(app: Application) -> laravel::Result<()> {
    let (port, server) = emulator(vec![
        Reply::Raw(b""),
        Reply::Raw(b"{\"status\":0,\"message\":\"OK\"}"),
        Reply::Raw(b"not json\n"),
        Reply::Raw(b"{\"status\":\"0\",\"message\":\"OK\"}\n"),
    ])
    .await;
    point_settings_at(port).await?;
    use_real_client(&app);

    let mut errors = Vec::new();
    for _ in 0..4 {
        errors.push(rcon_error(&rcon::reload_filter().await.unwrap_err()));
    }

    assert_eq!(
        errors,
        [
            "Plus RCON command 'reload_filter' returned an empty response",
            "Plus RCON command 'reload_filter' returned an invalid response frame",
            "Plus RCON command 'reload_filter' returned malformed JSON",
            "Plus RCON command 'reload_filter' returned an invalid response",
        ]
    );
    server.await.unwrap();

    Ok(())
}

#[laravel::test(app = short_read_timeout)]
async fn a_silent_emulator_times_out(app: Application) -> laravel::Result<()> {
    let (port, server) = emulator(vec![Reply::Silence]).await;
    point_settings_at(port).await?;
    use_real_client(&app);

    let error = rcon::reload_filter().await.unwrap_err();

    assert_eq!(
        rcon_error(&error),
        "Plus RCON command 'reload_filter' timed out waiting for a response"
    );
    server.await.unwrap();

    Ok(())
}

#[laravel::test]
async fn a_missing_host_and_port_is_a_configuration_error(app: Application) -> laravel::Result<()> {
    use_real_client(&app);

    let error = rcon::reload_filter().await.unwrap_err();

    assert_eq!(rcon_error(&error), "RCON host or port is not configured correctly");

    Ok(())
}

#[laravel::test(app = configured_by_env)]
async fn the_settings_win_over_the_environment(app: Application) -> laravel::Result<()> {
    let (port, server) = emulator(vec![ok()]).await;
    point_settings_at(port).await?;
    use_real_client(&app);

    rcon::reload_filter().await?;

    assert_eq!(server.await.unwrap().len(), 1);

    Ok(())
}

#[laravel::test(app = configured_by_env)]
async fn the_environment_is_used_without_settings(app: Application) -> laravel::Result<()> {
    use_real_client(&app);

    let error = rcon::reload_filter().await.unwrap_err();

    assert!(rcon_error(&error).starts_with("Unable to connect to RCON"));

    Ok(())
}

#[laravel::test]
async fn tests_use_a_fake_by_default(app: Application) -> laravel::Result<()> {
    let rcon = app.resolve::<RconClient>().await;

    rcon::give_badge(42, "ADM").await?;

    rcon.assert_sent("give_user_badge", &["42", "ADM"]);
    assert!(!rcon::is_connected().await);

    Ok(())
}

#[laravel::test]
async fn the_fake_can_act_connected_unreachable_or_rejecting(app: Application) -> laravel::Result<()> {
    app.swap(RconClient::fake().connected());
    assert!(rcon::is_connected().await);

    app.swap(RconClient::fake().unreachable());
    assert!(rcon_error(&rcon::reload_catalog().await.unwrap_err()).starts_with("Unable to connect"));

    app.swap(RconClient::fake().rejecting("offline"));
    assert_eq!(
        rcon_error(&rcon::reload_catalog().await.unwrap_err()),
        "Plus RCON command 'reload_catalog' was rejected: offline"
    );

    Ok(())
}

#[laravel::test]
async fn commands_wait_for_the_transaction_to_commit(app: Application) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake());
    let user = User::factory().create().await?;

    db::transaction(async |_| {
        rcon::give_badge(user.id, "ACH_Test1").await?;
        rcon.assert_nothing_sent();

        Ok(())
    })
    .await?;

    rcon.assert_sent("give_user_badge", &[&user.id.to_string(), "ACH_Test1"]);

    Ok(())
}

#[laravel::test]
async fn commands_are_dropped_when_the_transaction_rolls_back(app: Application) -> laravel::Result<()> {
    let rcon = app.swap(RconClient::fake());

    let result: laravel::Result<()> = db::transaction(async |_| {
        rcon::give_badge(42, "ACH_Test1").await?;

        Err(laravel::Error::msg("rollback"))
    })
    .await;

    assert!(result.is_err());
    rcon.assert_nothing_sent();

    Ok(())
}

use std::sync::Mutex;
use std::time::Duration;

use laravel::config::Section;
use laravel::container::singleton;
use laravel::db;
use laravel::errors::Status;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::config::rcon::RconConfig;
use crate::models::Settings;
use crate::support::php;

const MAX_FRAME_BYTES: usize = 4096;

const COMMANDS: [&str; 9] = [
    "alert_user",
    "disconnect_user",
    "give_user_badge",
    "give_user_currency",
    "reload_catalog",
    "reload_filter",
    "reload_user_motto",
    "reload_user_rank",
    "take_user_currency",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Credits,
    Duckets,
    Diamonds,
    Points,
}

impl Currency {
    fn rcon_name(self) -> &'static str {
        match self {
            Self::Credits => "credits",
            Self::Duckets => "duckets",
            Self::Diamonds => "diamonds",
            Self::Points => "gotw",
        }
    }
}

#[derive(Debug, thiserror::Error, Status)]
#[status(503)]
#[error("{0}")]
pub struct RconError(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RconResponse {
    pub status: i64,
    pub message: String,
}

impl RconResponse {
    pub fn is_successful(&self) -> bool {
        self.status == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentCommand {
    pub command: String,
    pub parameters: Vec<String>,
}

pub async fn is_connected() -> bool {
    match laravel::resolve::<RconClient>().await {
        Ok(client) => client.is_connected().await,
        Err(_) => false,
    }
}

/// Sends one command right away, even inside a transaction, and returns the emulator's reply.
pub async fn send_command(command: &str, parameters: Vec<String>) -> laravel::Result<RconResponse> {
    let client = laravel::resolve::<RconClient>().await?;

    Ok(client.send(command, &parameters).await?)
}

pub async fn give_currency(user_id: i32, currency: Currency, amount: i64) -> laravel::Result<()> {
    if amount == 0 {
        return Ok(());
    }
    if amount == i64::MIN {
        return Err(RconError("Plus RCON currency amount is out of range".to_owned()).into());
    }

    let command = if amount > 0 {
        "give_user_currency"
    } else {
        "take_user_currency"
    };

    dispatch(
        command,
        vec![
            user_id.to_string(),
            currency.rcon_name().to_owned(),
            amount.unsigned_abs().to_string(),
        ],
    )
    .await
}

pub async fn give_badge(user_id: i32, badge: &str) -> laravel::Result<()> {
    dispatch("give_user_badge", vec![user_id.to_string(), badge.to_owned()]).await
}

pub async fn reload_motto(user_id: i32, _motto: &str) -> laravel::Result<()> {
    dispatch("reload_user_motto", vec![user_id.to_string()]).await
}

pub async fn reload_rank(user_id: i32, _rank: u32) -> laravel::Result<()> {
    dispatch("reload_user_rank", vec![user_id.to_string()]).await
}

pub async fn alert_user(user_id: i32, message: &str) -> laravel::Result<()> {
    dispatch("alert_user", vec![user_id.to_string(), message.to_owned()]).await
}

pub async fn disconnect_user(user_id: i32) -> laravel::Result<()> {
    dispatch("disconnect_user", vec![user_id.to_string()]).await
}

pub async fn reload_catalog() -> laravel::Result<()> {
    dispatch("reload_catalog", Vec::new()).await
}

pub async fn reload_filter() -> laravel::Result<()> {
    dispatch("reload_filter", Vec::new()).await
}

/// Waits for the surrounding transaction to commit, so a rollback never reaches the emulator.
async fn dispatch(command: &'static str, parameters: Vec<String>) -> laravel::Result<()> {
    let client = laravel::resolve::<RconClient>().await?;

    db::after_commit(move || async move {
        let response = client.send(command, &parameters).await?;

        if !response.is_successful() {
            return Err(RconError(format!(
                "Plus RCON command '{command}' was rejected: {}",
                response.message
            ))
            .into());
        }

        Ok(())
    })
    .await
}

pub struct RconClient {
    mode: Mode,
}

enum Mode {
    Plus(RconConfig),
    Fake(FakeRcon),
}

#[singleton]
async fn rcon_client(config: Section<RconConfig>) -> laravel::Result<RconClient> {
    Ok(RconClient::plus(RconConfig::clone(&config)))
}

impl RconClient {
    pub fn plus(config: RconConfig) -> Self {
        Self {
            mode: Mode::Plus(config),
        }
    }

    /// A client that records commands instead of opening a socket. It reports the emulator
    /// as disconnected and accepts every command, like PHP's `FakeRcon`.
    pub fn fake() -> Self {
        Self {
            mode: Mode::Fake(FakeRcon::default()),
        }
    }

    pub fn connected(self) -> Self {
        self.with_fake(|fake| fake.connected = true)
    }

    pub fn unreachable(self) -> Self {
        self.with_fake(|fake| fake.unreachable = true)
    }

    pub fn rejecting(self, message: &str) -> Self {
        let message = message.to_owned();

        self.with_fake(|fake| fake.rejection = Some(message))
    }

    pub async fn is_connected(&self) -> bool {
        match &self.mode {
            Mode::Plus(config) => connect(config).await.is_ok(),
            Mode::Fake(fake) => fake.connected && !fake.unreachable,
        }
    }

    pub async fn send(&self, command: &str, parameters: &[String]) -> Result<RconResponse, RconError> {
        if !COMMANDS.contains(&command) {
            return Err(RconError(format!("Plus RCON command '{command}' is not supported")));
        }

        let payload = format!(
            "{}\n",
            php_json(&json!({ "command": command, "parameters": parameters }))
        );
        if payload.len() > MAX_FRAME_BYTES {
            return Err(RconError(format!(
                "Plus RCON command '{command}' exceeds the maximum request size"
            )));
        }

        match &self.mode {
            Mode::Plus(config) => exchange(config, command, payload.as_bytes()).await,
            Mode::Fake(fake) => fake.send(command, parameters),
        }
    }

    pub fn sent(&self) -> Vec<SentCommand> {
        self.recorder().sent.lock().unwrap().clone()
    }

    pub fn assert_sent(&self, command: &str, parameters: &[&str]) {
        let expected = SentCommand {
            command: command.to_owned(),
            parameters: parameters.iter().map(|parameter| (*parameter).to_owned()).collect(),
        };
        let sent = self.sent();

        assert!(
            sent.contains(&expected),
            "RCON command {expected:?} was not sent. Sent: {sent:?}"
        );
    }

    pub fn assert_not_sent(&self, command: &str) {
        let sent = self.sent();

        assert!(
            sent.iter().all(|sent| sent.command != command),
            "RCON command `{command}` was sent. Sent: {sent:?}"
        );
    }

    pub fn assert_nothing_sent(&self) {
        let sent = self.sent();

        assert!(sent.is_empty(), "RCON commands were sent: {sent:?}");
    }

    fn recorder(&self) -> &FakeRcon {
        match &self.mode {
            Mode::Fake(fake) => fake,
            Mode::Plus(_) => panic!("RCON is not faked"),
        }
    }

    fn with_fake(mut self, change: impl FnOnce(&mut FakeRcon)) -> Self {
        match &mut self.mode {
            Mode::Fake(fake) => change(fake),
            Mode::Plus(_) => panic!("RCON is not faked"),
        }

        self
    }
}

#[derive(Default)]
struct FakeRcon {
    connected: bool,
    unreachable: bool,
    rejection: Option<String>,
    sent: Mutex<Vec<SentCommand>>,
}

impl FakeRcon {
    fn send(&self, command: &str, parameters: &[String]) -> Result<RconResponse, RconError> {
        if self.unreachable {
            return Err(RconError("Unable to connect to fake RCON".to_owned()));
        }

        self.sent.lock().unwrap().push(SentCommand {
            command: command.to_owned(),
            parameters: parameters.to_vec(),
        });

        Ok(match &self.rejection {
            Some(message) => RconResponse {
                status: 1,
                message: message.clone(),
            },
            None => RconResponse {
                status: 0,
                message: "OK".to_owned(),
            },
        })
    }
}

async fn exchange(config: &RconConfig, command: &str, payload: &[u8]) -> Result<RconResponse, RconError> {
    let mut socket = connect(config).await?;
    let read_timeout = seconds(config.read_timeout_seconds);

    socket
        .write_all(payload)
        .await
        .and(socket.shutdown().await)
        .map_err(|_| RconError("RCON connection closed before the command was fully written".to_owned()))?;

    let frame = read_frame(&mut socket, read_timeout, command).await?;

    parse_response(command, &frame)
}

async fn connect(config: &RconConfig) -> Result<TcpStream, RconError> {
    let (host, port) = address(config)
        .await
        .ok_or_else(|| RconError("RCON host or port is not configured correctly".to_owned()))?;
    let host = host.trim_start_matches('[').trim_end_matches(']');

    match tokio::time::timeout(
        seconds(config.connect_timeout_seconds),
        TcpStream::connect((host, port)),
    )
    .await
    {
        Ok(Ok(socket)) => Ok(socket),
        Ok(Err(error)) => Err(RconError(format!("Unable to connect to RCON: {error}"))),
        Err(_) => Err(RconError("Unable to connect to RCON: connection timed out".to_owned())),
    }
}

async fn address(config: &RconConfig) -> Option<(String, u16)> {
    let settings = Settings::load().await.ok()?;

    let host = match settings.get("rcon_ip").map(str::trim) {
        Some(host) if !host.is_empty() => host.to_owned(),
        _ => config.host.as_deref().unwrap_or_default().trim().to_owned(),
    };
    let port = match settings.get("rcon_port") {
        Some(port) => u16::try_from(php::int(port)).ok(),
        None => config.port,
    };

    match (host.is_empty(), port) {
        (false, Some(port)) if port > 0 => Some((host, port)),
        _ => None,
    }
}

async fn read_frame(socket: &mut TcpStream, timeout: Duration, command: &str) -> Result<Vec<u8>, RconError> {
    let mut received = Vec::new();
    let mut chunk = [0_u8; 1024];

    let newline = loop {
        if let Some(position) = received.iter().position(|byte| *byte == b'\n')
            && position < MAX_FRAME_BYTES + 1
        {
            break Some(position);
        }
        if received.len() > MAX_FRAME_BYTES {
            break None;
        }

        match tokio::time::timeout(timeout, socket.read(&mut chunk)).await {
            Err(_) => {
                return Err(RconError(format!(
                    "Plus RCON command '{command}' timed out waiting for a response"
                )));
            }
            Ok(Ok(0)) | Ok(Err(_)) => break None,
            Ok(Ok(read)) => received.extend_from_slice(&chunk[..read]),
        }
    };

    let Some(newline) = newline else {
        if received.is_empty() {
            return Err(RconError(format!(
                "Plus RCON command '{command}' returned an empty response"
            )));
        }

        return Err(RconError(format!(
            "Plus RCON command '{command}' returned an invalid response frame"
        )));
    };

    let has_more = received.len() > newline + 1
        || matches!(
            tokio::time::timeout(timeout, socket.read(&mut chunk[..1])).await,
            Ok(Ok(read)) if read > 0
        );
    if has_more {
        return Err(RconError(format!(
            "Plus RCON command '{command}' returned more than one response frame"
        )));
    }

    received.truncate(newline);

    Ok(received)
}

fn parse_response(command: &str, frame: &[u8]) -> Result<RconResponse, RconError> {
    let decoded: Value = serde_json::from_slice(frame)
        .map_err(|_| RconError(format!("Plus RCON command '{command}' returned malformed JSON")))?;

    match (decoded["status"].as_i64(), decoded["message"].as_str()) {
        (Some(status), Some(message)) if decoded["status"].is_i64() || decoded["status"].is_u64() => Ok(RconResponse {
            status,
            message: message.to_owned(),
        }),
        _ => Err(RconError(format!(
            "Plus RCON command '{command}' returned an invalid response"
        ))),
    }
}

fn seconds(value: f64) -> Duration {
    Duration::from_secs_f64(value.max(0.1))
}

/// Encodes JSON the way PHP's `json_encode` does by default: slashes and non-ASCII text escaped.
fn php_json(value: &Value) -> String {
    let mut encoded = String::new();

    for character in value.to_string().chars() {
        match character {
            '/' => encoded.push_str("\\/"),
            character if character.is_ascii() => encoded.push(character),
            character => {
                let mut units = [0_u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    encoded.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }

    encoded
}

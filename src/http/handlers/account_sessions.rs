use laravel::prelude::*;
use serde::Serialize;

use crate::support::Data;

#[derive(Serialize)]
pub struct LoginSession {
    agent: Agent,
    ip_address: Option<String>,
    is_current_device: bool,
    last_active: String,
}

/// Names follow the PHP `jenssegers/agent` package, which reports `false` for an unknown name.
#[derive(Serialize)]
pub struct Agent {
    is_desktop: bool,
    platform: AgentName,
    browser: AgentName,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum AgentName {
    Known(&'static str),
    Unknown(bool),
}

/// Sessions live in Redis without a per-player index, so only the session making this request can be listed.
pub async fn index(request: Request) -> Json<Data<Vec<LoginSession>>> {
    let user_agent = request.header("user-agent").unwrap_or_default();

    Json(Data::new(vec![LoginSession {
        agent: agent(user_agent),
        ip_address: Some(request.ip().to_string()),
        is_current_device: true,
        last_active: laravel::now().format("%Y-%m-%dT%H:%M:%S+00:00").to_string(),
    }]))
}

fn agent(user_agent: &str) -> Agent {
    let mobile = ["Mobile", "Android", "iPhone", "iPad", "iPod", "Opera Mini", "IEMobile"]
        .iter()
        .any(|marker| user_agent.contains(marker));
    let robot = ["bot", "Bot", "crawl", "spider", "Spider"]
        .iter()
        .any(|marker| user_agent.contains(marker));

    Agent {
        is_desktop: !mobile && !robot,
        platform: name(platform(user_agent)),
        browser: name(browser(user_agent)),
    }
}

fn name(found: Option<&'static str>) -> AgentName {
    found.map_or(AgentName::Unknown(false), AgentName::Known)
}

fn platform(user_agent: &str) -> Option<&'static str> {
    const PLATFORMS: [(&str, &str); 10] = [
        ("Windows Phone", "WindowsPhoneOS"),
        ("Android", "AndroidOS"),
        ("iPhone", "iOS"),
        ("iPad", "iOS"),
        ("iPod", "iOS"),
        ("CrOS", "ChromeOS"),
        ("Windows", "Windows"),
        ("Mac OS X", "OS X"),
        ("Ubuntu", "Ubuntu"),
        ("Linux", "Linux"),
    ];

    PLATFORMS
        .iter()
        .find(|(marker, _)| user_agent.contains(marker))
        .map(|(_, platform)| *platform)
}

fn browser(user_agent: &str) -> Option<&'static str> {
    const BROWSERS: [(&str, &str); 11] = [
        ("Opera Mini", "Opera Mini"),
        ("OPR/", "Opera"),
        ("Opera", "Opera"),
        ("Edg", "Edge"),
        ("Vivaldi", "Vivaldi"),
        ("UCBrowser", "UCBrowser"),
        ("Chrome", "Chrome"),
        ("CriOS", "Chrome"),
        ("Firefox", "Firefox"),
        ("Safari", "Safari"),
        ("MSIE", "IE"),
    ];

    BROWSERS
        .iter()
        .find(|(marker, _)| user_agent.contains(marker))
        .map(|(_, browser)| *browser)
        .or_else(|| user_agent.contains("Trident").then_some("IE"))
}

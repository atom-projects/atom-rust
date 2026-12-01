use laravel::config::cors::{Allowed, Cors};
use laravel::config::{self, Env};
use laravel::time::ToSpan;
use url::Url;

const CREDENTIALED_PATHS: [&str; 15] = [
    "api/v1",
    "api/v1/*",
    "sanctum/csrf-cookie",
    "login",
    "logout",
    "register",
    "two-factor-challenge",
    "forgot-password",
    "reset-password/*",
    "user/settings/two-factor-authentication",
    "user/settings/two-factor-authentication/*",
    "user/confirm-password",
    "user/confirmed-password-status",
    "user/two-factor-*",
    "user/confirmed-two-factor-authentication",
];

#[config::section]
fn cors(env: &Env) -> Cors {
    let origins = env.get::<String>("ATOM_CORS_ORIGINS").unwrap_or_default();

    Cors {
        paths: CREDENTIALED_PATHS.map(str::to_owned).to_vec(),
        methods: Allowed::Any,
        origins: Allowed::only(exact_origins(&origins)),
        origin_patterns: Vec::new(),
        headers: Allowed::Any,
        exposed_headers: vec!["retry-after".parse().expect("a valid header name")],
        max_age: Some(0.seconds().into()),
        credentials: true,
    }
}

fn exact_origins(origins: &str) -> Vec<String> {
    origins
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.contains('*') && is_exact_origin(origin))
        .map(str::to_owned)
        .collect()
}

fn is_exact_origin(origin: &str) -> bool {
    Url::parse(origin)
        .is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.origin().ascii_serialization() == origin)
}

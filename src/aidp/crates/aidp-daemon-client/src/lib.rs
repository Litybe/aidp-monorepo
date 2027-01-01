//! How a process other than the daemon reaches it: address, token, headers and routes.

/// Environment variable holding the daemon base URL.
pub const ENV_GATEWAY_URL: &str = "AIDP_GATEWAY_URL";
/// Daemon address when neither a flag nor the environment names one.
pub const DEFAULT_GATEWAY_URL: &str = "http://127.0.0.1:3001";
/// Header carrying `Bearer <token>`.
pub const AUTHORIZATION: &str = "Authorization";
/// Header carrying the bare token.
pub const TOKEN_HEADER: &str = "X-Aidp-Token";
/// Health route.
pub const HEALTH_PATH: &str = "/api/health";
/// Route that stops the daemon.
pub const SHUTDOWN_PATH: &str = "/api/gateway/shutdown";
/// Route of the update status.
pub const UPDATE_PATH: &str = "/api/update";

const BEARER_PREFIX: &str = "Bearer ";
const LOOPBACK: &str = "http://127.0.0.1";

/// The daemon base URL: `explicit`, then `AIDP_GATEWAY_URL`, then the local default; empty values are ignored.
pub fn gateway_url(explicit: Option<&str>) -> String {
    let environment = std::env::var(ENV_GATEWAY_URL).ok();
    resolve_url(explicit, environment.as_deref())
}

fn resolve_url(explicit: Option<&str>, environment: Option<&str>) -> String {
    explicit
        .filter(|url| !url.is_empty())
        .or_else(|| environment.filter(|url| !url.is_empty()))
        .unwrap_or(DEFAULT_GATEWAY_URL)
        .trim_end_matches('/')
        .to_string()
}

/// The `Authorization` value for `token`; `None` when blank, which would read as a malformed credential.
pub fn bearer(token: &str) -> Option<String> {
    let token = token.trim();
    (!token.is_empty()).then(|| format!("{BEARER_PREFIX}{token}"))
}

/// The URL of `path` on the daemon of this machine listening on `port`.
pub fn loopback_url(port: u16, path: &str) -> String {
    format!("{LOOPBACK}:{port}{path}")
}

#[cfg(test)]
#[path = "../tests/unit/lib_tests.rs"]
mod tests;

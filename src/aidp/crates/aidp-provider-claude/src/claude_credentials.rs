//! Which credentials a Claude Code child keeps: the CLI login, or the ones of its provider entry.

use aidp_util::env::ALLOW_API_KEY_ENV;
use std::collections::BTreeMap;

use aidp_api_types::models::constants::host_auth::HOST_AUTH_ENV;

use crate::models::constants::claude_credentials::{
    ALLOW_API_KEY_ENABLED, ANTHROPIC_BASE_URL_ENV, CREDENTIAL_ENV, ENDPOINT_ENV,
    RESERVED_ENV_NAMES, RESERVED_ENV_PREFIXES,
};

/// The API-key variables of the daemon's environment, removed unless `AIDP_ALLOW_API_KEY=1`.
pub fn default_removals() -> Vec<String> {
    if std::env::var(ALLOW_API_KEY_ENV).ok().as_deref() == Some(ALLOW_API_KEY_ENABLED) {
        return Vec::new();
    }
    CREDENTIAL_ENV.map(str::to_string).to_vec()
}

/// True when a provider entry setting `names` brings its own endpoint or credential.
pub fn overrides_endpoint<'a>(mut names: impl Iterator<Item = &'a str>) -> bool {
    names.any(|name| ENDPOINT_ENV.contains(&name))
}

/// True when only a provider entry may set `name` (any case: Windows names are not case-sensitive).
pub fn is_reserved(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    RESERVED_ENV_PREFIXES
        .iter()
        .any(|prefix| upper.starts_with(prefix))
        || RESERVED_ENV_NAMES
            .iter()
            .chain(HOST_AUTH_ENV.iter())
            .any(|reserved| upper == *reserved)
}

/// The variables removed from the child of an entry whose resolved environment is `provider_env`.
/// An entry on its own endpoint keeps its `ANTHROPIC_*` values, loses every other inherited
/// endpoint or credential and the host session's login variables; any other entry behaves as `claude`.
pub fn removals(provider_env: &BTreeMap<String, String>, own_endpoint: bool) -> Vec<String> {
    if !own_endpoint {
        return default_removals();
    }
    CREDENTIAL_ENV
        .iter()
        .chain([&ANTHROPIC_BASE_URL_ENV])
        .filter(|name| !provider_env.contains_key(**name))
        .chain(HOST_AUTH_ENV.iter())
        .map(|name| name.to_string())
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/claude_credentials_tests.rs"]
mod tests;

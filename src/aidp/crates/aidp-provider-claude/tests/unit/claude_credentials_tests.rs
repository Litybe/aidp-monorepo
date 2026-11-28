//! Which variables each kind of provider entry keeps or loses in the child environment.

use std::collections::BTreeMap;
use std::sync::Arc;

use aidp_agents::{AgentProvider, ProviderEntry};
use aidp_core::process_runner::OsProcessRunner;
use aidp_testkit::EnvGuard;

use super::{default_removals, overrides_endpoint, removals};
use crate::claude_provider::ClaudeCodeProvider;
use crate::models::constants::claude_credentials::{
    ALLOW_API_KEY_ENV, ANTHROPIC_API_KEY_ENV, ANTHROPIC_AUTH_TOKEN_ENV, ANTHROPIC_BASE_URL_ENV,
    HOST_AUTH_ENV,
};

const ALIAS_ID: &str = "free";
const SOURCE: &str = "AIDP_TEST_FREE_KEY";

fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn alias(entry: ProviderEntry) -> ClaudeCodeProvider {
    ClaudeCodeProvider::new(Arc::new(OsProcessRunner)).with_alias(ALIAS_ID, &entry)
}

/// The built-in and an alias without an endpoint lose the inherited API keys, nothing else.
#[test]
fn no_own_endpoint_removes_only_the_api_keys() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, None)]);
    let expected = vec![
        ANTHROPIC_API_KEY_ENV.to_string(),
        ANTHROPIC_AUTH_TOKEN_ENV.to_string(),
    ];
    assert_eq!(removals(&BTreeMap::new(), false), expected);
    assert_eq!(default_removals(), expected);
}

/// `AIDP_ALLOW_API_KEY=1` keeps the inherited keys of a no-endpoint launch.
#[test]
fn allow_api_key_removes_nothing() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, Some("1"))]);
    assert!(removals(&BTreeMap::new(), false).is_empty());
}

/// An entry on its own endpoint keeps its own credential, loses the other one and the host login.
#[test]
fn own_endpoint_keeps_its_credential_and_drops_host_auth() {
    let provider_env = env(&[
        (ANTHROPIC_AUTH_TOKEN_ENV, "x"),
        (ANTHROPIC_BASE_URL_ENV, "u"),
    ]);
    let mut expected = vec![ANTHROPIC_API_KEY_ENV.to_string()];
    expected.extend(HOST_AUTH_ENV.map(str::to_string));
    assert_eq!(removals(&provider_env, true), expected);
}

/// `AIDP_ALLOW_API_KEY` does not change an alias on its own endpoint.
#[test]
fn own_endpoint_ignores_the_allow_switch() {
    let _env = EnvGuard::with(&[(ALLOW_API_KEY_ENV, Some("1"))]);
    let provider_env = env(&[(ANTHROPIC_AUTH_TOKEN_ENV, "x")]);
    assert!(removals(&provider_env, true).contains(&ANTHROPIC_API_KEY_ENV.to_string()));
}

/// A base URL, an API key or a token each make an endpoint override; other variables do not.
#[test]
fn endpoint_keys_are_detected() {
    for key in [
        ANTHROPIC_BASE_URL_ENV,
        ANTHROPIC_API_KEY_ENV,
        ANTHROPIC_AUTH_TOKEN_ENV,
    ] {
        assert!(overrides_endpoint([key].into_iter()));
    }
    assert!(!overrides_endpoint(
        ["OTHER", "ANTHROPIC_MODEL"].into_iter()
    ));
}

/// An alias reports its own id and name, lists no transcripts of its own and has no login to probe on its own endpoint.
#[test]
fn alias_identity_and_own_endpoint_behaviour() {
    let entry = ProviderEntry {
        env_from: env(&[(ANTHROPIC_AUTH_TOKEN_ENV, SOURCE)]),
        ..ProviderEntry::default()
    };
    let provider = alias(entry);
    assert_eq!(provider.id(), ALIAS_ID);
    assert_eq!(provider.display_name(), ALIAS_ID);
    assert!(provider.list_all_external_sessions().is_empty());
    assert!(provider.list_external_sessions(".").is_empty());
    assert!(provider.login_probe_command().is_none());
    let models_only = alias(ProviderEntry::default());
    assert!(models_only.login_probe_command().is_some());
    let builtin = ClaudeCodeProvider::new(Arc::new(OsProcessRunner));
    assert_eq!(builtin.id(), "claude");
    assert!(builtin.login_probe_command().is_some());
}

/// A missing `env_from` source fails the spec validation naming the variable.
#[test]
fn validate_spec_names_a_missing_source() {
    let _env = EnvGuard::with(&[(SOURCE, None)]);
    let provider = alias(ProviderEntry {
        env_from: env(&[(ANTHROPIC_AUTH_TOKEN_ENV, SOURCE)]),
        ..ProviderEntry::default()
    });
    let error = provider
        .validate_spec(&aidp_agents::AgentSpec::default())
        .unwrap_err()
        .to_string();
    assert!(error.contains(SOURCE), "{error}");
}

use super::*;

const SUBSCRIPTION_ALIAS: &str = "work";
const ENDPOINT_ALIAS: &str = "proxy";
const ENDPOINT_KEY: &str = "ANTHROPIC_BASE_URL";

fn alias(id: &str, env: &[(&str, &str)]) -> ClaudeCodeProvider {
    let entry = ProviderEntry {
        env: env
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect(),
        ..ProviderEntry::default()
    };
    ClaudeCodeProvider::new(Arc::new(aidp_core::process_runner::OsProcessRunner))
        .with_alias(id, &entry)
}

/// Only a launch on the CLI subscription has windows: the plain provider and an alias without an endpoint.
#[test]
fn an_endpoint_alias_is_off_the_subscription() {
    let plain = ClaudeCodeProvider::new(Arc::new(aidp_core::process_runner::OsProcessRunner));
    assert!(plain.on_subscription());
    assert!(alias(SUBSCRIPTION_ALIAS, &[("ANTHROPIC_MODEL", "x")]).on_subscription());
    assert!(!alias(ENDPOINT_ALIAS, &[(ENDPOINT_KEY, "http://127.0.0.1:3001")]).on_subscription());
}

/// Usage-window failures and the generic markers are quota errors; an ordinary failure is not.
#[test]
fn claude_quota_failures_are_recognised() {
    let provider = ClaudeCodeProvider::new(Arc::new(aidp_core::process_runner::OsProcessRunner));
    for text in [
        "Claude AI usage limit reached|1700000000",
        "5-hour limit reached, resets 3pm",
        "Weekly limit reached",
        "{\"type\":\"error\",\"error\":{\"type\":\"rate_limit_error\"}}",
        "API Error: 429 Too Many Requests",
    ] {
        assert!(provider.is_quota_failure(text), "{text}");
    }
    assert!(!provider.is_quota_failure("compile error in Player.cs"));
    assert!(!provider.is_quota_failure("Context limit reached, run /compact"));
    assert!(!provider.is_quota_failure("add a rate limit and a quota to the API"));
}

/// An alias that sets `CLAUDE_CONFIG_DIR` and no endpoint is on a subscription of its own.
#[test]
fn an_alias_with_its_own_config_dir_has_its_own_subscription() {
    assert!(alias(SUBSCRIPTION_ALIAS, &[("CLAUDE_CONFIG_DIR", "/work")]).own_subscription());
    assert!(!alias(SUBSCRIPTION_ALIAS, &[("ANTHROPIC_MODEL", "x")]).own_subscription());
    let plain = ClaudeCodeProvider::new(Arc::new(aidp_core::process_runner::OsProcessRunner));
    assert!(!plain.own_subscription());
    assert!(!alias(
        ENDPOINT_ALIAS,
        &[
            (ENDPOINT_KEY, "http://127.0.0.1:3001"),
            ("CLAUDE_CONFIG_DIR", "/work")
        ]
    )
    .own_subscription());
}

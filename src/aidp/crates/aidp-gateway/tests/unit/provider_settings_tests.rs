use super::*;
use aidp_agents::models::routing_conditions::RoutingConditions;
use aidp_agents::models::routing_rule::RoutingRule;
use aidp_agents::{ProviderEntry, ProviderRunner};

const CURRENT: &str = include_str!("../fixtures/provider_settings/current.json");
const NOW_MS: i64 = 1_800_000_000_000;
const COOLDOWN_END_MS: i64 = NOW_MS + 600_000;
const COOLDOWN_END_ISO: &str = "2027-01-15T08:10:00.000Z";
const TOKEN: &str = "stored-secret-value";

fn config() -> ProvidersConfig {
    ProvidersConfig::from_config_json(&serde_json::from_str(CURRENT).unwrap()).unwrap()
}

fn signals(cooldowns: &[(&str, i64)]) -> ProviderSignals {
    ProviderSignals {
        now_ms: NOW_MS,
        cooldowns: cooldowns
            .iter()
            .map(|(id, until)| (id.to_string(), *until))
            .collect(),
        ..ProviderSignals::default()
    }
}

fn probe(id: &str, found: bool) -> ProviderHealth {
    ProviderHealth {
        id: id.to_string(),
        program: id.to_string(),
        found,
        version: found.then(|| "1.2.3".to_string()),
    }
}

#[test]
fn claude_comes_first_without_an_entry_and_the_others_follow_by_id() {
    let mut config = config();
    config.entries.insert(
        "gemini".to_string(),
        ProviderEntry {
            runner: Some(ProviderRunner::Gemini),
            ..ProviderEntry::default()
        },
    );
    config
        .entries
        .insert(FAKE_PROVIDER.to_string(), ProviderEntry::default());
    let view = build_view(
        &RunnerRegistry::builtin(),
        &config,
        &signals(&[]),
        &[],
        true,
    );
    let ids: Vec<&str> = view.providers.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["claude", "free", "gemini"]);
    assert!(view.providers[0].builtin);
    assert_eq!(view.providers[0].runner, Some(ProviderRunner::Claude));
    assert!(!view.providers[1].builtin);
    assert_eq!(view.tiers, ["fable", "opus", "sonnet", "haiku"]);
    assert_eq!(view.runners, ["claude", "gemini"]);
    assert!(view.secrets_writable);
    assert_eq!(view.default.as_deref(), Some("claude"));
}

#[test]
fn a_secret_variable_never_carries_its_value() {
    let view = build_view(
        &RunnerRegistry::builtin(),
        &config(),
        &signals(&[]),
        &[],
        false,
    );
    let free = &view.providers[1];
    let serialized = serde_json::to_string(&view).unwrap();
    assert!(!serialized.contains(TOKEN));
    assert_eq!(
        free.env,
        [
            ProviderEnvView {
                name: "ANTHROPIC_AUTH_TOKEN".to_string(),
                secret: true,
                set: true,
                value: None,
            },
            ProviderEnvView {
                name: "ANTHROPIC_BASE_URL".to_string(),
                secret: false,
                set: true,
                value: Some("http://127.0.0.1:4000".to_string()),
            },
        ]
    );
    assert!(!view.secrets_writable);
}

#[test]
fn the_probe_and_the_cooldown_reach_the_row_with_the_routing_reason() {
    let view = build_view(
        &RunnerRegistry::builtin(),
        &config(),
        &signals(&[("free", COOLDOWN_END_MS)]),
        &[probe("claude", true), probe("free", false)],
        true,
    );
    let (claude, free) = (&view.providers[0], &view.providers[1]);
    assert!(claude.found);
    assert_eq!(claude.version.as_deref(), Some("1.2.3"));
    assert!(claude.on_subscription);
    assert_eq!(claude.cooldown_until, None);
    assert_eq!(claude.unavailable_reason, None);
    assert!(!free.found);
    assert!(!free.on_subscription);
    assert_eq!(free.cooldown_until.as_deref(), Some(COOLDOWN_END_ISO));
    assert_eq!(
        free.unavailable_reason.as_deref(),
        Some(format!("cooldown until {COOLDOWN_END_MS}").as_str())
    );
}

#[test]
fn an_ended_cooldown_is_not_reported() {
    let view = build_view(
        &RunnerRegistry::builtin(),
        &config(),
        &signals(&[("free", NOW_MS - 1)]),
        &[],
        true,
    );
    assert_eq!(view.providers[1].cooldown_until, None);
    assert_eq!(view.providers[1].unavailable_reason, None);
}

#[test]
fn the_matrix_carries_its_defaults_and_omits_absent_conditions() {
    let view = build_view(
        &RunnerRegistry::builtin(),
        &config(),
        &signals(&[]),
        &[],
        true,
    );
    let value = serde_json::to_value(&view.routing).unwrap();
    assert_eq!(value["claudeMaxUtilization"], 0.95);
    assert_eq!(value["cooldownMinutes"], 30);
    assert_eq!(
        value["rules"][0],
        serde_json::json!({
            "name": "decisions",
            "when": { "roles": ["planner", "reviewer"] },
            "use": ["claude", "free"]
        })
    );
}

#[test]
fn an_empty_config_lists_claude_alone_with_a_null_default() {
    let view = build_view(
        &RunnerRegistry::builtin(),
        &ProvidersConfig::default(),
        &signals(&[]),
        &[],
        true,
    );
    assert_eq!(view.providers.len(), 1);
    assert_eq!(view.default, None);
    let value = serde_json::to_value(&view).unwrap();
    assert!(value["default"].is_null());
    assert_eq!(value["providers"][0]["models"], serde_json::json!({}));
    assert_eq!(value["routing"]["default"], serde_json::json!([]));
}

#[test]
fn rules_serialize_with_their_use_key() {
    let rule = RoutingRule {
        name: "all".to_string(),
        when: RoutingConditions::default(),
        use_chain: vec!["claude".to_string()],
    };
    let value = serde_json::to_value(&rule).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "name": "all", "when": {}, "use": ["claude"] })
    );
}

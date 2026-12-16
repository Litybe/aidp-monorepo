use super::*;
use crate::models::provider_env_from_view::ProviderEnvFromView;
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

fn status(cooldowns: &[(&str, i64)]) -> Vec<RoutingStatus> {
    ["claude", "free"]
        .iter()
        .map(|id| RoutingStatus {
            provider: id.to_string(),
            on_subscription: *id == "claude",
            cooldown_until_ms: cooldowns
                .iter()
                .find(|(name, _)| name == id)
                .map(|(_, until)| *until)
                .filter(|until| *until > NOW_MS),
            unavailable: cooldowns
                .iter()
                .find(|(name, until)| name == id && *until > NOW_MS)
                .map(|(_, until)| format!("cooldown until {until}")),
        })
        .collect()
}

fn nothing_defined(_name: &str) -> bool {
    false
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
    let view = build_view(&config, &status(&[]), &[], true, &nothing_defined);
    let ids: Vec<&str> = view.providers.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(ids, ["claude", "free", "gemini"]);
    assert!(view.providers[0].builtin);
    assert_eq!(view.providers[0].runner, Some(ProviderRunner::Claude));
    assert!(!view.providers[1].builtin);
    assert_eq!(view.tiers, ["low", "medium", "high", "fabulous"]);
    assert_eq!(view.runners, ["claude", "gemini", "antigravity", "hermes"]);
    assert!(view.secrets_writable);
    assert_eq!(view.default.as_deref(), Some("claude"));
}

#[test]
fn a_secret_variable_never_carries_its_value() {
    let view = build_view(&config(), &status(&[]), &[], false, &nothing_defined);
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
        &config(),
        &status(&[("free", COOLDOWN_END_MS)]),
        &[probe("claude", true), probe("free", false)],
        true,
        &nothing_defined,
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
fn only_found_providers_of_the_closed_set_are_session_pickable() {
    let mut config = config();
    config
        .entries
        .insert("hermes-ro-x".to_string(), ProviderEntry::default());
    let health = [
        probe("claude", true),
        probe("free", true),
        probe("hermes-ro-x", true),
    ];
    let view = build_view(&config, &status(&[]), &health, true, &nothing_defined);
    let pickable = |id: &str| {
        view.providers
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .session_pickable
    };
    assert!(pickable("claude"));
    assert!(!pickable("free"));
    assert!(!pickable("hermes-ro-x"));
    let missing = build_view(
        &config,
        &status(&[]),
        &[probe("claude", false)],
        true,
        &nothing_defined,
    );
    assert!(!missing.providers.iter().any(|p| p.session_pickable));
}

#[test]
fn an_ended_cooldown_is_not_reported() {
    let view = build_view(
        &config(),
        &status(&[("free", NOW_MS - 1)]),
        &[],
        true,
        &nothing_defined,
    );
    assert_eq!(view.providers[1].cooldown_until, None);
    assert_eq!(view.providers[1].unavailable_reason, None);
}

#[test]
fn the_matrix_carries_its_defaults_and_omits_absent_conditions() {
    let view = build_view(&config(), &status(&[]), &[], true, &nothing_defined);
    let value = serde_json::to_value(&view.routing).unwrap();
    assert_eq!(value["maxUtilization"], 0.95);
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
        &ProvidersConfig::default(),
        &status(&[]),
        &[],
        true,
        &nothing_defined,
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

#[test]
fn an_env_from_link_shows_its_names_and_whether_the_daemon_defines_the_source() {
    let mut config = config();
    config
        .entries
        .get_mut("free")
        .unwrap()
        .env_from
        .insert("OPENAI_API_KEY".to_string(), "FREE_LLM_KEY".to_string());
    let view = build_view(&config, &status(&[]), &[], true, &|name| {
        name == "FREE_LLM_KEY"
    });
    assert_eq!(
        view.providers[1].env_from,
        [ProviderEnvFromView {
            name: "OPENAI_API_KEY".to_string(),
            source: "FREE_LLM_KEY".to_string(),
            defined: Some(true),
        }]
    );
}

#[test]
fn a_remote_view_withholds_defined_masks_args_and_url_userinfo_and_hides_the_version() {
    let mut config = config();
    let free = config.entries.get_mut("free").unwrap();
    free.args = vec!["--api-key".to_string(), "sk-arg-secret".to_string()];
    free.env.insert(
        "ANTHROPIC_BASE_URL".to_string(),
        "http://user:pass@host:4000/path@x".to_string(),
    );
    free.env_from
        .insert("OPENAI_API_KEY".to_string(), "FREE_LLM_KEY".to_string());
    let health = [probe("free", true)];
    let remote = build_view(&config, &status(&[]), &health, false, &|_| true);
    let text = serde_json::to_string(&remote).unwrap();
    assert!(!text.contains("sk-arg-secret") && !text.contains("user:pass"));
    assert!(!text.contains("defined") && !text.contains("1.2.3"));
    assert_eq!(remote.providers[1].args, ["…", "…"]);
    assert_eq!(
        remote.providers[1].env[1].value.as_deref(),
        Some("http://…@host:4000/path@x")
    );
    let local = build_view(&config, &status(&[]), &health, true, &|_| true);
    assert!(serde_json::to_string(&local)
        .unwrap()
        .contains("sk-arg-secret"));
    assert!(serde_json::to_string(&local)
        .unwrap()
        .contains("\"defined\":true"));
}

use std::path::Path;

use aidp_agents::{ProvidersConfig, RouteKind};
use aidp_gateway::routing::{decisions_file, preview, save_cooldowns};

use super::{delegated_launch, route_request};

const CONFIG: &str = include_str!("../fixtures/agent_routing/config.json");
const NOW_MS: i64 = 5_000_000;
const TIER: &str = "sonnet";
const PERMISSION_MODE: &str = "acceptEdits";
const GEMINI: &str = "gemini";
const ANTHROPIC_CREDENTIALS: [&str; 2] = ["ANTHROPIC_API_KEY", "CLAUDE_CODE_OAUTH_TOKEN"];

fn config() -> ProvidersConfig {
    let json: serde_json::Value = serde_json::from_str(CONFIG).unwrap();
    ProvidersConfig::from_config_json(&json).unwrap()
}

/// Port of `preview_without_a_state_dir_applies_the_rules`.
#[test]
fn preview_without_a_state_dir_applies_the_rules() {
    let request = route_request(
        "planner",
        TIER,
        RouteKind::Delegation,
        None,
        None,
        "plan it",
    );
    let decision = preview(None, &config(), &request, NOW_MS);
    assert_eq!(decision.rule, "decisions");
    assert_eq!(decision.chain, ["claude", "gemini"]);
    assert_eq!(decision.chosen, "claude");
    assert!(decision.availability.iter().all(|entry| entry.available));
}

/// Port of `preview_matches_kind_and_stage`.
#[test]
fn preview_matches_kind_and_stage() {
    let request = route_request("executor", TIER, RouteKind::Stage, None, Some("build"), "");
    assert_eq!(preview(None, &config(), &request, NOW_MS).chosen, "free");
    let session = route_request(
        "executor",
        TIER,
        RouteKind::Session,
        None,
        Some("build"),
        "",
    );
    assert_eq!(preview(None, &config(), &session, NOW_MS).rule, "default");
}

/// Port of `preview_honours_the_persisted_cooldown`; it also leaves the decision log untouched.
#[test]
fn preview_honours_the_persisted_cooldown() {
    let directory = tempfile::tempdir().unwrap();
    save_cooldowns(
        directory.path(),
        &[("claude".to_string(), NOW_MS + 1)].into_iter().collect(),
    );
    let request = route_request("planner", TIER, RouteKind::Delegation, None, None, "");
    let decision = preview(Some(directory.path()), &config(), &request, NOW_MS);
    assert_eq!(decision.chosen, "gemini");
    assert_eq!(decision.skipped().len(), 1);
    let later = preview(Some(directory.path()), &config(), &request, NOW_MS + 1);
    assert_eq!(later.chosen, "claude");
    assert!(!decisions_file(directory.path()).exists());
}

/// Port of `the_chosen_provider_becomes_a_delegated_launch`: the pick launches like an explicit one.
#[test]
fn the_chosen_provider_becomes_a_delegated_launch() {
    let request = route_request("executor", TIER, RouteKind::Stage, None, Some("build"), "");
    let decision = preview(None, &config(), &request, NOW_MS);
    let (_, spec) = delegated_launch(
        &config(),
        &decision.chosen,
        TIER,
        PERMISSION_MODE,
        None,
        Path::new("."),
    )
    .unwrap();
    assert_eq!(spec.model.as_deref(), Some("auto:coding"));
}

/// The credentials of Claude never reach a delegated Gemini agent.
#[test]
fn a_delegated_gemini_launch_drops_the_anthropic_credentials() {
    let _env = aidp_testkit::EnvGuard::with(&ANTHROPIC_CREDENTIALS.map(|name| (name, Some("set"))));
    let (_, spec) = delegated_launch(
        &config(),
        GEMINI,
        TIER,
        PERMISSION_MODE,
        None,
        Path::new("."),
    )
    .unwrap();
    for name in ANTHROPIC_CREDENTIALS {
        assert!(spec.env_remove.iter().any(|removed| removed == name));
    }
}

use std::collections::BTreeMap;

use crate::config::ProvidersConfig;
use crate::models::constants::routing::GENERIC_QUOTA_MARKERS;
use crate::models::enums::agent_error::AgentError;
use crate::models::enums::route_kind::RouteKind;
use crate::models::provider_signals::ProviderSignals;
use crate::models::rate_window_signal::RateWindowSignal;
use crate::models::resolve_request::ResolveRequest;
use crate::models::route_request::RouteRequest;
use crate::routing::{
    has_quota_marker, resolve_routed, resolve_screened, route, route_screened, select_chain,
};

const FIXTURE: &str = include_str!("../fixtures/routing/config.json");
const NOW_MS: i64 = 1_000_000;
const DEFAULT_RULE: &str = "default";

fn config_from(text: &str) -> Result<ProvidersConfig, AgentError> {
    let json: serde_json::Value = serde_json::from_str(text).unwrap();
    ProvidersConfig::from_config_json(&json)
}

fn config() -> ProvidersConfig {
    config_from(FIXTURE).unwrap()
}

fn request(role: &str, tier: Option<&str>) -> RouteRequest {
    RouteRequest {
        role: role.to_string(),
        tier: tier.map(str::to_string),
        prompt_chars: 100,
        ..RouteRequest::default()
    }
}

fn signals() -> ProviderSignals {
    ProviderSignals {
        now_ms: NOW_MS,
        ..ProviderSignals::default()
    }
}

fn windows_of(
    provider: &str,
    utilization: f64,
    resets_at_ms: i64,
) -> BTreeMap<String, Vec<RateWindowSignal>> {
    let window = RateWindowSignal {
        name: "five_hour".to_string(),
        utilization,
        resets_at_ms,
    };
    BTreeMap::from([(provider.to_string(), vec![window])])
}

fn chain_of(request: &RouteRequest) -> (String, Vec<String>) {
    select_chain(request, &config())
}

/// Config with one rule whose conditions are replaced by `conditions` (a JSON object).
fn config_with_rule(conditions: &str) -> ProvidersConfig {
    let text = format!(
        r#"{{"providers":{{"free":{{"runner":"claude"}}}},"routing":{{"default":["claude"],"rules":[{{"name":"only","when":{conditions},"use":["free"]}}]}}}}"#
    );
    config_from(&text).unwrap()
}

#[test]
fn the_fixture_parses_with_its_thresholds() {
    let parsed = config();
    assert_eq!(parsed.routing.rules.len(), 6);
    assert_eq!(parsed.routing.max_utilization, 0.9);
    assert_eq!(parsed.routing.cooldown_minutes, 10);
    assert_eq!(parsed.default_id(), "auto");
}

#[test]
fn thresholds_default_when_unstated() {
    let parsed = config_from(r#"{"routing":{"default":["claude"]}}"#).unwrap();
    assert_eq!(parsed.routing.max_utilization, 0.95);
    assert_eq!(parsed.routing.cooldown_minutes, 30);
}

#[test]
fn an_unknown_provider_in_a_chain_is_refused_by_name() {
    let error = config_from(r#"{"routing":{"default":["claude","ghost","phantom"]}}"#).unwrap_err();
    let message = error.to_string();
    assert!(
        message.contains("ghost") && message.contains("phantom"),
        "{message}"
    );
    assert!(message.contains("routing.default"));
}

#[test]
fn an_unknown_provider_in_a_rule_names_the_rule() {
    let error =
        config_from(r#"{"routing":{"rules":[{"name":"r1","use":["ghost"]}]}}"#).unwrap_err();
    assert!(error.to_string().contains("r1") && error.to_string().contains("ghost"));
}

#[test]
fn auto_inside_a_chain_is_refused() {
    let error = config_from(r#"{"routing":{"default":["auto"]}}"#).unwrap_err();
    assert!(error.to_string().contains("auto"));
}

#[test]
fn an_auto_entry_and_an_empty_chain_and_a_bad_threshold_are_refused() {
    assert!(config_from(r#"{"providers":{"auto":{"runner":"claude"}}}"#).is_err());
    assert!(config_from(r#"{"routing":{"rules":[{"name":"r","use":[]}]}}"#).is_err());
    assert!(config_from(r#"{"routing":{"max_utilization":1.5}}"#).is_err());
    assert!(config_from(r#"{"routing":{"surprise":1}}"#).is_err());
    assert!(config_from(
        r#"{"routing":{"rules":[{"name":"r","when":{"role":["x"]},"use":["claude"]}]}}"#
    )
    .is_err());
}

#[test]
fn auto_is_a_known_provider_id_everywhere() {
    assert!(config().knows("auto"));
    assert!(ProvidersConfig::default().knows("auto"));
}

#[test]
fn rules_are_evaluated_in_order_and_the_first_match_wins() {
    let mut planner_opus = request("planner", Some("opus"));
    planner_opus.kind = RouteKind::Stage;
    assert_eq!(chain_of(&planner_opus).0, "decisions");
    let mut executor_opus = request("executor", Some("opus"));
    executor_opus.kind = RouteKind::Stage;
    assert_eq!(chain_of(&executor_opus).0, "heavy");
}

#[test]
fn no_match_takes_the_default_chain() {
    let (rule, chain) = chain_of(&request("executor", Some("sonnet")));
    assert_eq!(rule, DEFAULT_RULE);
    assert_eq!(chain, ["gemini", "free", "claude"]);
}

#[test]
fn every_stated_condition_must_hold() {
    let mut session_opus = request("executor", Some("opus"));
    session_opus.kind = RouteKind::Session;
    assert_eq!(chain_of(&session_opus).0, DEFAULT_RULE);
}

#[test]
fn each_list_matches_on_any_item_ignoring_case() {
    assert_eq!(chain_of(&request("Reviewer", None)).0, "decisions");
    let mut fable = request("executor", Some("FABLE"));
    fable.kind = RouteKind::Stage;
    assert_eq!(chain_of(&fable).0, "heavy");
    assert_eq!(
        chain_of(&request("executor", Some("haiku"))).0,
        "mechanical"
    );
}

#[test]
fn prompt_length_bounds_are_inclusive() {
    let mut big = request("executor", None);
    big.prompt_chars = 60_000;
    assert_eq!(chain_of(&big).0, "big-input");
    big.prompt_chars = 59_999;
    assert_eq!(chain_of(&big).0, DEFAULT_RULE);
    let parsed = config_with_rule(r#"{"max_prompt_chars":10}"#);
    let mut short = request("executor", None);
    short.prompt_chars = 10;
    assert_eq!(select_chain(&short, &parsed).0, "only");
    short.prompt_chars = 11;
    assert_eq!(select_chain(&short, &parsed).0, DEFAULT_RULE);
}

#[test]
fn keywords_match_case_insensitively_in_the_text() {
    let parsed = config_with_rule(r#"{"keywords":["Refactor","migrate"]}"#);
    let mut asked = request("executor", None);
    asked.text = "please MIGRATE the table".to_string();
    assert_eq!(select_chain(&asked, &parsed).0, "only");
    asked.text = "write docs".to_string();
    assert_eq!(select_chain(&asked, &parsed).0, DEFAULT_RULE);
}

#[test]
fn a_conditionless_rule_matches_everything() {
    let parsed = config_with_rule("{}");
    assert_eq!(select_chain(&request("executor", None), &parsed).0, "only");
}

#[test]
fn template_and_stage_conditions_need_both() {
    let mut asked = request("executor", None);
    asked.template = Some("dev".to_string());
    assert_eq!(chain_of(&asked).0, DEFAULT_RULE);
    asked.stage = Some("build".to_string());
    assert_eq!(chain_of(&asked).0, "scoped");
}

#[test]
fn keywords_and_length_combine() {
    let mut asked = request("executor", None);
    asked.prompt_chars = 15;
    asked.text = "fix a typo".to_string();
    assert_eq!(chain_of(&asked).0, "small");
    asked.prompt_chars = 50;
    assert_eq!(chain_of(&asked).0, DEFAULT_RULE);
}

#[test]
fn without_a_routing_key_the_chain_is_the_configured_default() {
    let bare = config_from(r#"{"providers":{"default":"auto"}}"#).unwrap();
    assert_eq!(
        select_chain(&request("executor", None), &bare).1,
        ["claude"]
    );
    let named = config_from(r#"{"providers":{"default":"fake"}}"#).unwrap();
    assert_eq!(select_chain(&request("executor", None), &named).1, ["fake"]);
}

#[test]
fn the_first_available_provider_is_chosen() {
    let decision = route(&request("planner", None), &config(), &signals());
    assert_eq!(decision.rule, "decisions");
    assert_eq!(decision.chosen, "claude");
    assert!(!decision.none_available);
    assert!(decision.skipped().is_empty());
}

#[test]
fn a_window_at_the_threshold_skips_its_provider_until_it_resets() {
    let mut exhausted = signals();
    exhausted.windows = windows_of("claude", 0.9, NOW_MS + 1);
    let decision = route(&request("planner", None), &config(), &exhausted);
    assert_eq!(decision.chosen, "gemini");
    assert_eq!(decision.skipped().len(), 1);
    assert!(decision.skipped()[0]
        .reason
        .as_deref()
        .unwrap()
        .contains("five_hour at 90%"));
    exhausted.windows = windows_of("claude", 0.89, NOW_MS + 1);
    assert_eq!(
        route(&request("planner", None), &config(), &exhausted).chosen,
        "claude"
    );
    exhausted.windows = windows_of("claude", 0.99, NOW_MS);
    assert_eq!(
        route(&request("planner", None), &config(), &exhausted).chosen,
        "claude"
    );
}

#[test]
fn a_provider_that_reported_no_window_ignores_another_providers_window() {
    let mut exhausted = signals();
    exhausted.windows = windows_of("claude", 1.0, NOW_MS + 1);
    let decision = route(&request("executor", Some("haiku")), &config(), &exhausted);
    assert_eq!(decision.chosen, "free");
}

#[test]
fn a_cooldown_skips_a_provider_until_its_end() {
    let mut cooling = signals();
    cooling.cooldowns = BTreeMap::from([("gemini".to_string(), NOW_MS + 5)]);
    let decision = route(&request("executor", None), &config(), &cooling);
    assert_eq!(decision.chosen, "free");
    assert!(decision.skipped()[0]
        .reason
        .as_deref()
        .unwrap()
        .starts_with("cooldown until"));
    cooling.now_ms = NOW_MS + 5;
    assert_eq!(
        route(&request("executor", None), &config(), &cooling).chosen,
        "gemini"
    );
}

#[test]
fn when_nothing_is_available_the_first_of_the_chain_is_chosen_and_flagged() {
    let mut all = signals();
    all.cooldowns = ["claude", "gemini", "free"]
        .into_iter()
        .map(|id| (id.to_string(), NOW_MS + 1))
        .collect();
    let decision = route(&request("planner", None), &config(), &all);
    assert_eq!(decision.chosen, "claude");
    assert!(decision.none_available);
    assert_eq!(decision.skipped().len(), 3);
}

#[test]
fn resolve_routed_leaves_an_explicit_provider_alone() {
    let explicit = ResolveRequest {
        launch_override: Some("free".to_string()),
        tier: Some("haiku".to_string()),
        ..ResolveRequest::default()
    };
    let (resolved, decision) =
        resolve_routed(&explicit, &request("executor", None), &config(), &signals()).unwrap();
    assert_eq!(resolved.provider, "free");
    assert_eq!(resolved.model.as_deref(), Some("auto:fast"));
    assert!(decision.is_none());
}

#[test]
fn resolve_routed_maps_the_tier_through_the_chosen_provider() {
    let asked = ResolveRequest {
        launch_override: Some("auto".to_string()),
        tier: Some("haiku".to_string()),
        ..ResolveRequest::default()
    };
    let (resolved, decision) = resolve_routed(
        &asked,
        &request("executor", Some("haiku")),
        &config(),
        &signals(),
    )
    .unwrap();
    assert_eq!(resolved.provider, "free");
    assert_eq!(resolved.model.as_deref(), Some("auto:fast"));
    assert_eq!(decision.unwrap().rule, "mechanical");
}

#[test]
fn the_config_default_auto_routes_too() {
    let asked = ResolveRequest::default();
    let (resolved, decision) =
        resolve_routed(&asked, &request("executor", None), &config(), &signals()).unwrap();
    assert_eq!(resolved.provider, "gemini");
    assert_eq!(decision.unwrap().rule, DEFAULT_RULE);
}

#[test]
fn generic_quota_markers_are_recognised_and_normal_failures_are_not() {
    for text in [
        "[API Error: 429 Too Many Requests]",
        "You exceeded your current quota",
        "Rate limit exceeded, retry later",
        "{\"type\":\"rate_limit_error\"}",
    ] {
        assert!(has_quota_marker(text, &GENERIC_QUOTA_MARKERS), "{text}");
    }
    assert!(!has_quota_marker(
        "compile error in Player.cs",
        &GENERIC_QUOTA_MARKERS
    ));
    for text in [
        "the task is about rate limit handling and quota math",
        "context limit exceeded",
        "",
    ] {
        assert!(!has_quota_marker(text, &GENERIC_QUOTA_MARKERS), "{text}");
    }
    assert!(has_quota_marker("Usage Limit reached", &["usage limit"]));
}

/// New: a provider that refuses the launch is skipped with its reason, like an unavailable one.
#[test]
fn a_provider_that_refuses_the_launch_is_skipped_with_its_reason() {
    let refuses =
        |provider: &str| (provider == "claude").then(|| "refuses the launch: no".to_string());
    let decision = route_screened(&request("planner", None), &config(), &signals(), &refuses);
    assert_eq!(decision.chosen, "gemini");
    assert_eq!(decision.skipped().len(), 1);
    assert_eq!(decision.skipped()[0].provider, "claude");
    assert_eq!(
        decision.skipped()[0].reason.as_deref(),
        Some("refuses the launch: no")
    );
    let asked = ResolveRequest {
        launch_override: Some("auto".to_string()),
        ..ResolveRequest::default()
    };
    let (resolved, _) = resolve_screened(
        &asked,
        &request("planner", None),
        &config(),
        &signals(),
        &refuses,
    )
    .unwrap();
    assert_eq!(resolved.provider, "gemini");
}

/// An autonomous pinned launch falls back to the chain when its pinned provider is saturated,
/// remapping the tier to the fallback provider's model; an interactive launch stays pinned.
#[test]
fn pinned_provider_falls_back_only_when_opted_in_and_unavailable() {
    let mut saturated = signals();
    saturated.windows.insert(
        "claude".to_string(),
        vec![crate::RateWindowSignal {
            name: "five_hour".to_string(),
            utilization: 0.96,
            resets_at_ms: NOW_MS + 60_000,
        }],
    );
    let pinned_autonomous = ResolveRequest {
        stage_provider: Some("claude".to_string()),
        tier: Some("haiku".to_string()),
        fallback_on_unavailable: true,
        ..ResolveRequest::default()
    };
    let (resolved, decision) = resolve_screened(
        &pinned_autonomous,
        &request("executor", None),
        &config(),
        &saturated,
        &|_| None,
    )
    .unwrap();
    assert_eq!(resolved.provider, "gemini");
    let decision = decision.expect("fallback decision");
    assert_eq!(decision.chosen, "gemini");
    assert!(!decision.none_available);
    assert_eq!(decision.skipped()[0].provider, "claude");

    let (healthy, healthy_decision) = resolve_screened(
        &pinned_autonomous,
        &request("executor", None),
        &config(),
        &signals(),
        &|_| None,
    )
    .unwrap();
    assert_eq!(healthy.provider, "claude");
    assert!(healthy_decision.is_none());

    let (refused, refused_decision) = resolve_screened(
        &pinned_autonomous,
        &request("executor", None),
        &config(),
        &signals(),
        &|id| (id == "claude").then(|| "refuses the launch".to_string()),
    )
    .unwrap();
    assert_eq!(refused.provider, "claude");
    assert!(refused_decision.is_none());

    let mut held = signals();
    held.budget_holds.insert("claude".to_string(), NOW_MS + 1);
    let (moved, _) = resolve_screened(
        &pinned_autonomous,
        &request("executor", None),
        &config(),
        &held,
        &|_| None,
    )
    .unwrap();
    assert_eq!(moved.provider, "gemini");

    let pinned_interactive = ResolveRequest {
        fallback_on_unavailable: false,
        ..pinned_autonomous
    };
    let (kept, interactive_decision) = resolve_screened(
        &pinned_interactive,
        &request("executor", None),
        &config(),
        &saturated,
        &|_| None,
    )
    .unwrap();
    assert_eq!(kept.provider, "claude");
    assert!(interactive_decision.is_none());
}

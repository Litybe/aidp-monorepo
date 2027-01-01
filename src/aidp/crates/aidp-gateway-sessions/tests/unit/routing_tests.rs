use std::collections::BTreeMap;

use aidp_agents::{ProviderAvailability, RouteKind, RouteRequest, RoutingDecision};
use serde_json::{json, Value};

use super::{
    cooldown_end, decision_record, decisions_file, load_cooldowns, outcome_record, prune_decisions,
    prune_decisions_within, replace_if_unchanged, save_cooldowns, signals, signals_from_state_dir,
};
use aidp_agents::models::rate_limit_window::RateLimitWindow;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::rate_limit_info::RateLimitInfo;

const NOW_MS: i64 = 2_000_000;

fn rate_limit(five_hour: f64, resets_at_seconds: i64) -> RateLimitInfo {
    RateLimitInfo {
        status: "allowed".to_string(),
        is_using_overage: false,
        five_hour: Some(RateLimitWindow {
            utilization: five_hour,
            resets_at: resets_at_seconds,
        }),
        seven_day: None,
        observed_at: NOW_MS,
    }
}

fn decision() -> RoutingDecision {
    RoutingDecision {
        rule: "decisions".to_string(),
        chain: vec!["claude".to_string(), "gemini".to_string()],
        availability: vec![
            ProviderAvailability {
                provider: "claude".to_string(),
                available: false,
                reason: Some("cooldown until 2100000".to_string()),
            },
            ProviderAvailability {
                provider: "gemini".to_string(),
                available: true,
                reason: None,
            },
        ],
        chosen: "gemini".to_string(),
        none_available: false,
    }
}

fn request() -> RouteRequest {
    RouteRequest {
        role: "planner".to_string(),
        tier: Some("opus".to_string()),
        kind: RouteKind::Stage,
        template: Some("dev".to_string()),
        stage: Some("plan".to_string()),
        prompt_chars: 42,
        text: "ignored".to_string(),
    }
}

/// Cooldowns survive a save and a load, and the ones that ended are dropped.
#[test]
fn cooldowns_round_trip_and_expired_ones_are_dropped() {
    let directory = tempfile::tempdir().unwrap();
    let stored = BTreeMap::from([
        ("claude".to_string(), NOW_MS + 10),
        ("gemini".to_string(), NOW_MS),
    ]);
    save_cooldowns(directory.path(), &stored);
    let loaded = load_cooldowns(directory.path(), NOW_MS);
    assert_eq!(
        loaded,
        BTreeMap::from([("claude".to_string(), NOW_MS + 10)])
    );
    assert!(load_cooldowns(directory.path(), NOW_MS + 10).is_empty());
}

/// A missing or corrupt file reads as no cooldown.
#[test]
fn an_absent_or_corrupt_cooldown_file_reads_empty() {
    let directory = tempfile::tempdir().unwrap();
    assert!(load_cooldowns(directory.path(), NOW_MS).is_empty());
    std::fs::write(super::cooldowns_file(directory.path()), "{not json").unwrap();
    assert!(load_cooldowns(directory.path(), NOW_MS).is_empty());
}

/// A cooldown lasts its minutes from the moment it starts.
#[test]
fn a_cooldown_ends_after_its_minutes() {
    assert_eq!(cooldown_end(NOW_MS, 30), NOW_MS + 30 * 60_000);
}

fn subscription(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// The windows of a snapshot become signals of every provider on the subscription, the reset time in milliseconds.
#[test]
fn rate_limit_windows_become_signals_of_the_subscription_providers() {
    let reported = BTreeMap::from([("claude".to_string(), rate_limit(0.97, 3_000))]);
    let built = signals(
        &subscription(&["claude", "work"]),
        &[],
        &reported,
        &BTreeMap::new(),
        NOW_MS,
    );
    assert_eq!(built.now_ms, NOW_MS);
    for id in ["claude", "work"] {
        assert_eq!(built.windows[id].len(), 1);
        assert_eq!(built.windows[id][0].name, "five_hour");
        assert_eq!(built.windows[id][0].resets_at_ms, 3_000_000);
    }
    let none = signals(
        &subscription(&["claude"]),
        &[],
        &BTreeMap::new(),
        &BTreeMap::new(),
        NOW_MS,
    );
    assert!(none.windows.is_empty());
}

/// A provider off the subscription reports windows that no routing decision reads.
#[test]
fn a_snapshot_of_a_provider_off_the_subscription_is_ignored() {
    let reported = BTreeMap::from([("proxy".to_string(), rate_limit(0.99, 3_000))]);
    let built = signals(
        &subscription(&["claude"]),
        &[],
        &reported,
        &BTreeMap::new(),
        NOW_MS,
    );
    assert!(built.windows.is_empty());
}

/// The freshest snapshot among the subscription providers wins.
#[test]
fn the_freshest_subscription_snapshot_wins() {
    let mut older = rate_limit(0.1, 3_000);
    older.observed_at = NOW_MS - 5;
    let reported = BTreeMap::from([
        ("claude".to_string(), older),
        ("work".to_string(), rate_limit(0.96, 3_000)),
    ]);
    let built = signals(
        &subscription(&["claude", "work"]),
        &[],
        &reported,
        &BTreeMap::new(),
        NOW_MS,
    );
    assert_eq!(built.windows["claude"][0].utilization, 0.96);
}

/// A process without the daemon reads the newest snapshot and the live cooldowns of the state dir.
#[test]
fn signals_from_a_state_dir_read_both_files() {
    let directory = tempfile::tempdir().unwrap();
    crate::usage::append_rate_limit(directory.path(), &rate_limit(0.5, 1_000));
    crate::usage::append_rate_limit(directory.path(), &rate_limit(0.99, 3_000));
    save_cooldowns(
        directory.path(),
        &BTreeMap::from([("gemini".to_string(), NOW_MS + 1)]),
    );
    let read = signals_from_state_dir(directory.path(), &subscription(&["claude"]), &[], NOW_MS);
    assert_eq!(read.windows["claude"][0].utilization, 0.99);
    assert_eq!(read.cooldowns["gemini"], NOW_MS + 1);
}

/// The persisted snapshot is the shared account's: an isolated subscription gets none of it.
#[test]
fn signals_from_a_state_dir_leave_isolated_subscriptions_without_windows() {
    let directory = tempfile::tempdir().unwrap();
    crate::usage::append_rate_limit(directory.path(), &rate_limit(0.99, 3_000));
    let read = signals_from_state_dir(
        directory.path(),
        &subscription(&["claude", "other_account"]),
        &subscription(&["other_account"]),
        NOW_MS,
    );
    assert_eq!(read.windows["claude"][0].utilization, 0.99);
    assert!(!read.windows.contains_key("other_account"));
}

/// Pruning drops the lines older than the cutoff, keeps the rest, and leaves the file alone when nothing goes.
#[test]
fn pruning_the_decision_log_drops_only_old_lines_and_rewrites_only_on_change() {
    let directory = tempfile::tempdir().unwrap();
    let file = decisions_file(directory.path());
    let old = json!({"event": "decision", "at": "2020-01-01T00:00:00.000Z"});
    let recent = json!({"event": "outcome", "at": "2030-01-01T00:00:00.000Z"});
    std::fs::write(&file, format!("{old}\n{recent}\n")).unwrap();
    let cutoff = "2025-01-01T00:00:00.000Z";
    assert_eq!(prune_decisions(directory.path(), Some(cutoff)), 1);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        format!("{recent}\n")
    );
    let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
    assert_eq!(prune_decisions(directory.path(), Some(cutoff)), 0);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        modified
    );
}

/// The decision line is flat, camelCase and carries every field, null when unknown.
#[test]
fn the_decision_record_serialises_with_a_stable_shape() {
    let record = decision_record("d-1", &request(), &decision(), Some("s-1"), None);
    let mut value = serde_json::to_value(&record).unwrap();
    assert!(value["at"].is_string());
    value["at"] = Value::Null;
    assert_eq!(
        value,
        json!({
            "event": "decision",
            "decisionId": "d-1",
            "at": null,
            "kind": "stage",
            "role": "planner",
            "tier": "opus",
            "template": "dev",
            "stage": "plan",
            "promptChars": 42,
            "rule": "decisions",
            "chain": ["claude", "gemini"],
            "skipped": [{"provider": "claude", "available": false, "reason": "cooldown until 2100000"}],
            "chosen": "gemini",
            "noneAvailable": false,
            "sessionId": "s-1",
            "runId": null
        })
    );
}

/// The outcome line names the decision it closes.
#[test]
fn the_outcome_record_serialises_with_a_stable_shape() {
    let record = outcome_record("s-1", "gemini", SessionStatus::Failed, true, Some(1));
    let mut value = serde_json::to_value(&record).unwrap();
    value["at"] = Value::Null;
    assert_eq!(
        value,
        json!({
            "event": "outcome",
            "decisionId": "s-1",
            "at": null,
            "sessionId": "s-1",
            "provider": "gemini",
            "outcome": "failed",
            "quotaError": true,
            "exitCode": 1
        })
    );
}

const AUTO_CONFIG: &str = include_str!("../fixtures/routing/queued_config.json");

fn config_of(text: &str) -> aidp_agents::ProvidersConfig {
    aidp_agents::ProvidersConfig::from_config_json(&serde_json::from_str(text).unwrap()).unwrap()
}

/// New: a preview without a state dir reads no quota state and logs nothing; with one it
/// honours the persisted cooldown, and `route_and_record` appends its decision once.
#[test]
fn a_preview_honours_the_persisted_cooldown_and_only_route_and_record_logs() {
    let config = config_of(AUTO_CONFIG);
    let directory = tempfile::tempdir().unwrap();
    let ask = aidp_agents::RouteRequest::default();
    assert_eq!(super::preview(None, &config, &ask, NOW_MS).chosen, "alpha");
    save_cooldowns(
        directory.path(),
        &BTreeMap::from([("alpha".to_string(), NOW_MS + 1)]),
    );
    assert_eq!(
        super::preview(Some(directory.path()), &config, &ask, NOW_MS).chosen,
        "beta"
    );
    assert!(!decisions_file(directory.path()).exists());
    let decision =
        super::route_and_record(directory.path(), &config, &ask, "d-1", NOW_MS, &|_| None);
    assert_eq!(decision.chosen, "beta");
    let text = std::fs::read_to_string(decisions_file(directory.path())).unwrap();
    assert_eq!(text.lines().count(), 1);
}

/// With the retention off only the size bound trims the log, oldest lines first.
#[test]
fn the_decision_log_is_bounded_by_size_even_without_a_retention() {
    let directory = tempfile::tempdir().unwrap();
    let file = decisions_file(directory.path());
    let lines: Vec<String> = (0..4)
        .map(|index| {
            json!({"event": "decision", "at": "2030-01-01T00:00:00.000Z", "n": index}).to_string()
        })
        .collect();
    std::fs::write(&file, format!("{}\n", lines.join("\n"))).unwrap();
    assert_eq!(prune_decisions(directory.path(), None), 0);
    let two_lines = lines[2].len() + lines[3].len() + 2;
    assert_eq!(prune_decisions_within(directory.path(), None, two_lines), 2);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        format!("{}\n{}\n", lines[2], lines[3])
    );
}

/// A line another process appended since the read makes the rewrite skip, so it is never lost.
#[test]
fn a_rewrite_of_a_log_that_grew_since_it_was_read_is_skipped() {
    let directory = tempfile::tempdir().unwrap();
    let file = decisions_file(directory.path());
    std::fs::write(&file, "{\"a\":1}\n").unwrap();
    assert!(!replace_if_unchanged(&file, 3, "{}\n"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":1}\n");
    assert!(replace_if_unchanged(&file, 8, "{}\n"));
}

/// An alias on its own account takes its windows from its own snapshot only, and gives none to the shared ones.
#[test]
fn an_isolated_subscription_alias_does_not_share_the_snapshot() {
    let mut older = rate_limit(0.1, 3_000);
    older.observed_at = NOW_MS - 5;
    let reported = BTreeMap::from([
        ("claude".to_string(), older),
        ("other_account".to_string(), rate_limit(0.99, 3_000)),
    ]);
    let built = signals(
        &subscription(&["claude", "other_account", "quiet"]),
        &subscription(&["other_account", "quiet"]),
        &reported,
        &BTreeMap::new(),
        NOW_MS,
    );
    assert_eq!(built.windows["claude"][0].utilization, 0.1);
    assert_eq!(built.windows["other_account"][0].utilization, 0.99);
    assert!(!built.windows.contains_key("quiet"));
}

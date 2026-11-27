//! Routing state on disk and the signals the matrix reads: cooldowns, rate-limit windows, decision log.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aidp_agents::models::constants::routing::MILLIS_PER_MINUTE;
use aidp_agents::routing::seconds_to_millis;
use aidp_agents::{
    ProviderSignals, ProvidersConfig, RateWindowSignal, RouteRequest, RoutingDecision,
};
use serde::Serialize;

use crate::models::constants::routing::{
    COOLDOWNS_FILE, DECISIONS_FILE, WINDOW_FIVE_HOUR, WINDOW_SEVEN_DAY,
};
use crate::models::enums::routing_event::RoutingEvent;
use crate::models::enums::session_status::SessionStatus;
use crate::models::provider_cooldowns::ProviderCooldowns;
use crate::models::routing_decision_record::RoutingDecisionRecord;
use crate::models::routing_outcome_record::RoutingOutcomeRecord;
use crate::sessions::{RateLimitInfo, RateLimitWindow};
use crate::store::{append_jsonl, read_json, write_json};
use crate::time::now_iso;

/// The routing decision log of a state dir.
pub fn decisions_file(state_dir: &Path) -> PathBuf {
    state_dir.join(DECISIONS_FILE)
}

/// The persisted cooldown ends of a state dir.
pub fn cooldowns_file(state_dir: &Path) -> PathBuf {
    state_dir.join(COOLDOWNS_FILE)
}

/// The cooldowns still running at `now_ms`; empty when the file is absent or unreadable.
pub fn load_cooldowns(state_dir: &Path, now_ms: i64) -> BTreeMap<String, i64> {
    let stored: ProviderCooldowns =
        read_json(&cooldowns_file(state_dir), ProviderCooldowns::default());
    stored
        .until_ms
        .into_iter()
        .filter(|(_, until)| *until > now_ms)
        .collect()
}

/// Persists the cooldown ends; a failure is logged, never raised.
pub fn save_cooldowns(state_dir: &Path, cooldowns: &BTreeMap<String, i64>) {
    let stored = ProviderCooldowns {
        until_ms: cooldowns.clone(),
    };
    if let Err(error) = write_json(&cooldowns_file(state_dir), &stored) {
        tracing::warn!(%error, "provider cooldowns not saved");
    }
}

/// The end of a cooldown that starts at `now_ms` and lasts `minutes`.
pub fn cooldown_end(now_ms: i64, minutes: u64) -> i64 {
    now_ms.saturating_add((minutes as i64).saturating_mul(MILLIS_PER_MINUTE))
}

fn window_signal(name: &str, window: &RateLimitWindow) -> RateWindowSignal {
    RateWindowSignal {
        name: name.to_string(),
        utilization: window.utilization,
        resets_at_ms: seconds_to_millis(window.resets_at),
    }
}

/// The signals of one instant from the last rate-limit snapshot and the cooldowns.
pub fn signals(
    rate_limit: Option<&RateLimitInfo>,
    cooldowns: &BTreeMap<String, i64>,
    now_ms: i64,
) -> ProviderSignals {
    let windows = rate_limit
        .map(|info| {
            [
                (WINDOW_FIVE_HOUR, &info.five_hour),
                (WINDOW_SEVEN_DAY, &info.seven_day),
            ]
            .into_iter()
            .filter_map(|(name, window)| window.as_ref().map(|window| window_signal(name, window)))
            .collect()
        })
        .unwrap_or_default();
    ProviderSignals {
        now_ms,
        windows,
        cooldowns: cooldowns.clone(),
    }
}

/// The signals a process without the daemon reads: the persisted snapshot and cooldowns.
pub fn signals_from_state_dir(state_dir: &Path, now_ms: i64) -> ProviderSignals {
    let newest = crate::usage::read_rate_limit_history(state_dir, 1);
    signals(newest.first(), &load_cooldowns(state_dir, now_ms), now_ms)
}

/// The `decision` line for `decision`, taken for `request`.
pub fn decision_record(
    decision_id: &str,
    request: &RouteRequest,
    decision: &RoutingDecision,
    session_id: Option<&str>,
    run_id: Option<&str>,
) -> RoutingDecisionRecord {
    RoutingDecisionRecord {
        event: RoutingEvent::Decision,
        decision_id: decision_id.to_string(),
        at: now_iso(),
        kind: request.kind,
        role: request.role.clone(),
        tier: request.tier.clone(),
        template: request.template.clone(),
        stage: request.stage.clone(),
        prompt_chars: request.prompt_chars,
        rule: decision.rule.clone(),
        chain: decision.chain.clone(),
        skipped: decision.skipped().into_iter().cloned().collect(),
        chosen: decision.chosen.clone(),
        none_available: decision.none_available,
        session_id: session_id.map(str::to_string),
        run_id: run_id.map(str::to_string),
    }
}

/// The `outcome` line of the session that ended `status`.
pub fn outcome_record(
    session_id: &str,
    provider: &str,
    status: SessionStatus,
    quota_error: bool,
    exit_code: Option<i32>,
) -> RoutingOutcomeRecord {
    RoutingOutcomeRecord {
        event: RoutingEvent::Outcome,
        decision_id: session_id.to_string(),
        at: now_iso(),
        session_id: session_id.to_string(),
        provider: provider.to_string(),
        outcome: status,
        quota_error,
        exit_code,
    }
}

/// Appends one line to the decision log of `state_dir`.
pub fn append_record<T: Serialize>(state_dir: &Path, record: &T) {
    append_jsonl(&decisions_file(state_dir), record);
}

/// Routes `request` against the persisted signals of `state_dir` and logs the decision.
pub fn route_and_record(
    state_dir: &Path,
    config: &ProvidersConfig,
    request: &RouteRequest,
    decision_id: &str,
    now_ms: i64,
) -> RoutingDecision {
    let decision = aidp_agents::route(request, config, &signals_from_state_dir(state_dir, now_ms));
    append_record(
        state_dir,
        &decision_record(decision_id, request, &decision, None, None),
    );
    decision
}

#[cfg(test)]
#[path = "../tests/unit/routing_tests.rs"]
mod routing_tests;

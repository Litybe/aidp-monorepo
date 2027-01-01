//! Routing state on disk and the signals the matrix reads: cooldowns, rate-limit windows, decision log.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aidp_agents::routing::seconds_to_millis;
use aidp_agents::{
    ProviderSignals, ProvidersConfig, RateWindowSignal, RouteRequest, RoutingDecision,
};
use aidp_tickets::budget::WindowKind;
use aidp_util::time::MILLIS_PER_MINUTE;
use serde::Serialize;
use serde_json::Value;

use crate::models::constants::routing::{COOLDOWNS_FILE, DECISIONS_FILE, MAX_DECISIONS_BYTES};
use crate::models::enums::routing_event::RoutingEvent;
use crate::models::provider_cooldowns::ProviderCooldowns;
use crate::models::routing_decision_record::RoutingDecisionRecord;
use crate::models::routing_outcome_record::RoutingOutcomeRecord;
use aidp_agents::models::rate_limit_window::RateLimitWindow;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::rate_limit_info::RateLimitInfo;
use aidp_gateway_base::store::{append_jsonl, read_json, write_json, write_text};
use aidp_gateway_base::time::now_iso;
use aidp_util::sync::lock;

const AT_KEY: &str = "at";

/// Serializes this process's appends with its pruning; another process appending is caught by the length check of the rewrite.
static DECISIONS_LOCK: Mutex<()> = Mutex::new(());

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

fn window_signals(info: &RateLimitInfo) -> Vec<RateWindowSignal> {
    [
        (WindowKind::FiveHour.wire_name(), &info.five_hour),
        (WindowKind::SevenDay.wire_name(), &info.seven_day),
    ]
    .into_iter()
    .filter_map(|(name, window)| window.as_ref().map(|window| window_signal(name, window)))
    .collect()
}

/// The signals of one instant. Providers on `subscription` share one account, so each gets the
/// windows of the freshest snapshot any of them reported; the others have no windows. A provider
/// in `isolated` is on an account of its own: its windows come only from its own snapshot.
pub fn signals(
    subscription: &[String],
    isolated: &[String],
    rate_limits: &BTreeMap<String, RateLimitInfo>,
    cooldowns: &BTreeMap<String, i64>,
    now_ms: i64,
) -> ProviderSignals {
    let shared: Vec<&String> = subscription
        .iter()
        .filter(|id| !isolated.contains(id))
        .collect();
    let freshest = shared
        .iter()
        .filter_map(|id| rate_limits.get(*id))
        .max_by_key(|info| info.observed_at);
    let mut windows: BTreeMap<String, Vec<RateWindowSignal>> = freshest
        .map(|info| {
            shared
                .iter()
                .map(|id| ((*id).clone(), window_signals(info)))
                .collect()
        })
        .unwrap_or_default();
    for id in subscription.iter().filter(|id| isolated.contains(id)) {
        if let Some(info) = rate_limits.get(id) {
            windows.insert(id.clone(), window_signals(info));
        }
    }
    ProviderSignals {
        now_ms,
        windows,
        cooldowns: cooldowns.clone(),
        ..ProviderSignals::default()
    }
}

/// The signals a process without the daemon reads: the persisted newest snapshot, which only the
/// shared account feeds and so counts for no provider of `isolated`, and the persisted cooldowns.
pub fn signals_from_state_dir(
    state_dir: &Path,
    subscription: &[String],
    isolated: &[String],
    now_ms: i64,
) -> ProviderSignals {
    let newest = crate::usage::read_rate_limit_history(state_dir, 1);
    let rate_limits = newest
        .into_iter()
        .flat_map(|info| {
            subscription
                .iter()
                .filter(|id| !isolated.contains(id))
                .map(move |id| (id.clone(), info.clone()))
        })
        .collect();
    signals(
        subscription,
        isolated,
        &rate_limits,
        &load_cooldowns(state_dir, now_ms),
        now_ms,
    )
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
    let _serialized = lock(&DECISIONS_LOCK);
    append_jsonl(&decisions_file(state_dir), record);
}

/// Drops the lines of the decision log logged before `cutoff` (RFC 3339, millisecond precision;
/// none when `None`) and the oldest ones beyond `MAX_DECISIONS_BYTES`. Returns how many went.
pub fn prune_decisions(state_dir: &Path, cutoff: Option<&str>) -> usize {
    prune_decisions_within(state_dir, cutoff, MAX_DECISIONS_BYTES)
}

fn prune_decisions_within(state_dir: &Path, cutoff: Option<&str>, max_bytes: usize) -> usize {
    let _serialized = lock(&DECISIONS_LOCK);
    let file = decisions_file(state_dir);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return 0;
    };
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let kept: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| {
            cutoff.is_none_or(|cutoff| {
                serde_json::from_str::<Value>(line)
                    .ok()
                    .and_then(|value| value.get(AT_KEY).and_then(Value::as_str).map(str::to_owned))
                    .is_none_or(|at| at.as_str() >= cutoff)
            })
        })
        .collect();
    let mut bytes: usize = kept.iter().map(|line| line.len() + 1).sum();
    let mut oldest = 0;
    while bytes > max_bytes && oldest < kept.len() {
        bytes -= kept[oldest].len() + 1;
        oldest += 1;
    }
    let kept = &kept[oldest..];
    let dropped = lines.len() - kept.len();
    if dropped == 0 {
        return 0;
    }
    let text_out: String = kept.iter().map(|line| format!("{line}\n")).collect();
    if replace_if_unchanged(&file, text.len() as u64, &text_out) {
        dropped
    } else {
        0
    }
}

/// Replaces `file` with `text` only when it still has the `read_length` it was read with: a line
/// another process appended meanwhile makes this pass skip, to be redone at the next one.
fn replace_if_unchanged(file: &Path, read_length: u64, text: &str) -> bool {
    if !std::fs::metadata(file).is_ok_and(|metadata| metadata.len() == read_length) {
        return false;
    }
    match write_text(file, text) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(%error, "routing decisions not pruned");
            false
        }
    }
}

/// The decision for `request` from the persisted quota state of `state_dir`, or from an empty
/// one without it, for a process that has no daemon. Nothing is written.
pub fn preview(
    state_dir: Option<&Path>,
    config: &ProvidersConfig,
    request: &RouteRequest,
    now_ms: i64,
) -> RoutingDecision {
    preview_screened(state_dir, config, request, now_ms, &|_| None)
}

/// [`preview`] where `refuses` gives the reason a provider cannot run the launch, skipping it.
pub fn preview_screened(
    state_dir: Option<&Path>,
    config: &ProvidersConfig,
    request: &RouteRequest,
    now_ms: i64,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> RoutingDecision {
    let signals = match state_dir {
        Some(directory) => {
            let (subscription, isolated) = crate::builtin_providers::subscription_providers(config);
            signals_from_state_dir(directory, &subscription, &isolated, now_ms)
        }
        None => ProviderSignals {
            now_ms,
            ..ProviderSignals::default()
        },
    };
    aidp_agents::routing::route_screened(request, config, &signals, refuses)
}

/// [`preview`] of the persisted state of `state_dir`, with the decision appended to its log.
pub fn route_and_record(
    state_dir: &Path,
    config: &ProvidersConfig,
    request: &RouteRequest,
    decision_id: &str,
    now_ms: i64,
    refuses: &dyn Fn(&str) -> Option<String>,
) -> RoutingDecision {
    let decision = preview_screened(Some(state_dir), config, request, now_ms, refuses);
    append_record(
        state_dir,
        &decision_record(decision_id, request, &decision, None, None),
    );
    decision
}

#[cfg(test)]
#[path = "../tests/unit/routing_tests.rs"]
mod routing_tests;

//! Multi-provider budget evaluation shared by the dispatcher and the flow rate-limit guard.

use std::collections::BTreeMap;

use aidp_agents::routing::select_chain;
use aidp_agents::{ProvidersConfig, RouteRequest};
use aidp_tickets::budget::{self, BudgetStats, RateSnapshot, Verdict, Window, WindowKind};
use aidp_tickets::config::BudgetConfig;
use aidp_tickets::dispatcher_state::{BudgetState, ProviderBudgetState};
use aidp_tickets::models::budget_inputs::BudgetInputs;
use aidp_tickets::models::enums::verdict_kind::VerdictKind;
use aidp_util::time::{iso_of_millis, millis_of, MILLIS_PER_SECOND};

use crate::models::constants::multi_budget::{
    UNCONSTRAINED_MAX_LAUNCHES, WHY_COOLDOWN_FR, WHY_NO_PROVIDER_FR, WINDOW_FIVE_HOUR_LABEL_FR,
    WINDOW_SEVEN_DAY_LABEL_FR,
};
use crate::models::launch_reserves::LaunchReserves;
use crate::models::multi_budget_evaluation::MultiBudgetEvaluation;
use crate::models::provider_budget_input::ProviderBudgetInput;
use aidp_agents::models::rate_limit_window::RateLimitWindow;
use aidp_gateway_base::models::rate_limit_info::RateLimitInfo;

/// Converts a gateway [`RateLimitInfo`] into the pure ticket-crate [`RateSnapshot`].
pub fn to_rate_snapshot(info: &RateLimitInfo) -> RateSnapshot {
    let window = |w: &RateLimitWindow| Window {
        utilization: w.utilization,
        resets_at_s: w.resets_at,
    };
    RateSnapshot {
        status: info.status.clone(),
        is_using_overage: info.is_using_overage,
        five_hour: info.five_hour.as_ref().map(window),
        seven_day: info.seven_day.as_ref().map(window),
        observed_at_ms: info.observed_at,
    }
}

/// Ordered, deduplicated routing chain evaluated by the dispatcher and flow guard.
pub fn routing_chain(config: &ProvidersConfig) -> Vec<String> {
    let (_, raw) = select_chain(&RouteRequest::default(), config);
    let mut chain = Vec::new();
    for provider in raw {
        if !chain.contains(&provider) {
            chain.push(provider);
        }
    }
    chain
}

fn window_label_fr(window: &WindowKind) -> &'static str {
    match window {
        WindowKind::FiveHour => WINDOW_FIVE_HOUR_LABEL_FR,
        WindowKind::SevenDay => WINDOW_SEVEN_DAY_LABEL_FR,
    }
}

fn verdict_summary(verdict: &Verdict, custom_why: Option<&str>) -> (VerdictKind, usize, String) {
    match verdict {
        Verdict::Allow { max_launches, .. } => (VerdictKind::Allow, *max_launches, String::new()),
        Verdict::Conservative { max_launches, why } => {
            (VerdictKind::Conservative, *max_launches, (*why).to_string())
        }
        Verdict::Wait {
            window,
            utilization,
            limit,
            ..
        } => {
            let why = match custom_why {
                Some(text) => text.to_string(),
                None => format!(
                    "fenêtre {} à {}% ≥ {}%",
                    window_label_fr(window),
                    (*utilization * 100.0).round(),
                    (*limit * 100.0).round()
                ),
            };
            (VerdictKind::Wait, 0, why)
        }
        Verdict::Paused { why } => (VerdictKind::Paused, 0, why.clone()),
    }
}

fn is_launchable(verdict: &Verdict) -> bool {
    matches!(
        verdict,
        Verdict::Allow { max_launches, .. } | Verdict::Conservative { max_launches, .. }
            if *max_launches > 0
    )
}

fn is_open(verdict: &Verdict) -> bool {
    matches!(
        verdict,
        Verdict::Allow { .. } | Verdict::Conservative { .. }
    )
}

struct EvaluatedEntry {
    provider: String,
    verdict: Verdict,
    custom_why: Option<String>,
    snapshot: Option<RateSnapshot>,
    unreflected: usize,
    state: ProviderBudgetState,
}

fn evaluate_one(
    input: &ProviderBudgetInput,
    running_dispatcher: usize,
    mix: &[String],
    stats: &BudgetStats,
    cfg: &BudgetConfig,
    now_ms: i64,
    reserves: LaunchReserves,
) -> EvaluatedEntry {
    let LaunchReserves {
        five_hour: reserve_5h,
        seven_day: reserve_7d,
    } = reserves;
    let snapshot = input.rate_limit.as_ref().map(to_rate_snapshot);
    let (verdict, custom_why) =
        if let Some(until_ms) = input.cooldown_until_ms.filter(|until| *until > now_ms) {
            (
                Verdict::Wait {
                    until_ms,
                    window: WindowKind::FiveHour,
                    utilization: 1.0,
                    limit: cfg.max_utilization_5h,
                },
                Some(WHY_COOLDOWN_FR.to_string()),
            )
        } else if let Some(cap) = input
            .monthly_cap
            .as_ref()
            .filter(|cap| cap.resets_at_ms > now_ms && cap.utilization >= cfg.max_utilization_7d)
        {
            let why = format!(
                "plafond mensuel à {}% ≥ {}%",
                (cap.utilization * 100.0).round(),
                (cfg.max_utilization_7d * 100.0).round()
            );
            (
                Verdict::Wait {
                    until_ms: cap.resets_at_ms,
                    window: WindowKind::SevenDay,
                    utilization: cap.utilization,
                    limit: cfg.max_utilization_7d,
                },
                Some(why),
            )
        } else if !input.on_subscription {
            (
                Verdict::Allow {
                    max_launches: UNCONSTRAINED_MAX_LAUNCHES,
                    headroom_5h: 1.0,
                    headroom_7d: 1.0,
                    reserve_5h,
                    reserve_7d,
                },
                None,
            )
        } else {
            (
                budget::verdict(&BudgetInputs {
                    snap: snapshot.as_ref(),
                    running_dispatcher,
                    unreflected: input.unreflected,
                    mix,
                    stats,
                    cfg,
                    now_ms,
                }),
                None,
            )
        };

    let (verdict_label, max_launches, why) = verdict_summary(&verdict, custom_why.as_deref());
    let wait_until = match &verdict {
        Verdict::Wait { until_ms, .. } => iso_of_millis(*until_ms),
        _ => None,
    };
    let state = ProviderBudgetState {
        provider: input.provider.clone(),
        verdict: verdict_label.as_str().to_string(),
        available: is_open(&verdict),
        max_launches,
        why,
        utilization_5h: snapshot
            .as_ref()
            .and_then(|s| s.five_hour.as_ref())
            .map(|w| w.utilization),
        utilization_7d: snapshot
            .as_ref()
            .and_then(|s| s.seven_day.as_ref())
            .map(|w| w.utilization),
        utilization_monthly: input.monthly_cap.as_ref().map(|cap| cap.utilization),
        resets_at_5h: snapshot
            .as_ref()
            .and_then(|s| s.five_hour.as_ref())
            .and_then(|w| iso_of_millis(w.resets_at_s * MILLIS_PER_SECOND)),
        resets_at_7d: snapshot
            .as_ref()
            .and_then(|s| s.seven_day.as_ref())
            .and_then(|w| iso_of_millis(w.resets_at_s * MILLIS_PER_SECOND)),
        wait_until,
    };
    EvaluatedEntry {
        provider: input.provider.clone(),
        verdict,
        custom_why,
        snapshot,
        unreflected: input.unreflected,
        state,
    }
}

/// Evaluates every provider in `inputs` and combines them into one dispatcher verdict.
pub fn evaluate_multi_budget(
    inputs: &[ProviderBudgetInput],
    running_dispatcher: usize,
    mix: &[String],
    stats: &BudgetStats,
    cfg: &BudgetConfig,
    now_ms: i64,
) -> MultiBudgetEvaluation {
    let (reserve_5h, reserve_7d) = stats.reserve_for(mix, cfg);
    if inputs.is_empty() {
        return MultiBudgetEvaluation {
            verdict: Verdict::Paused {
                why: WHY_NO_PROVIDER_FR.to_string(),
            },
            custom_why: None,
            snapshot: None,
            reserve_5h,
            reserve_7d,
            unreflected: 0,
            active_provider: None,
            fallback_from: None,
            providers: Vec::new(),
        };
    }
    let evaluated: Vec<EvaluatedEntry> = inputs
        .iter()
        .map(|input| {
            evaluate_one(
                input,
                running_dispatcher,
                mix,
                stats,
                cfg,
                now_ms,
                LaunchReserves {
                    five_hour: reserve_5h,
                    seven_day: reserve_7d,
                },
            )
        })
        .collect();
    let providers: Vec<ProviderBudgetState> =
        evaluated.iter().map(|entry| entry.state.clone()).collect();

    let chosen_open = evaluated
        .iter()
        .enumerate()
        .find(|(_, entry)| is_launchable(&entry.verdict))
        .or_else(|| {
            evaluated
                .iter()
                .enumerate()
                .find(|(_, entry)| is_open(&entry.verdict))
        });

    if let Some((index, chosen)) = chosen_open {
        let fallback_from = (index > 0).then(|| inputs[0].provider.clone());
        return MultiBudgetEvaluation {
            verdict: chosen.verdict.clone(),
            custom_why: chosen.custom_why.clone(),
            snapshot: chosen.snapshot.clone(),
            reserve_5h,
            reserve_7d,
            unreflected: chosen.unreflected,
            active_provider: Some(chosen.provider.clone()),
            fallback_from,
            providers,
        };
    }

    let earliest_wait = evaluated
        .iter()
        .filter_map(|entry| match &entry.verdict {
            Verdict::Wait { until_ms, .. } => Some((*until_ms, entry)),
            _ => None,
        })
        .min_by_key(|(until_ms, _)| *until_ms)
        .map(|(_, entry)| entry);
    let chosen = earliest_wait.unwrap_or(&evaluated[0]);
    MultiBudgetEvaluation {
        verdict: chosen.verdict.clone(),
        custom_why: chosen.custom_why.clone(),
        snapshot: chosen.snapshot.clone(),
        reserve_5h,
        reserve_7d,
        unreflected: chosen.unreflected,
        active_provider: None,
        fallback_from: None,
        providers,
    }
}

/// The providers `eval` gives no launch to, with the instant (ms) each reopens; one with none is
/// held until the next evaluation.
pub fn budget_holds(eval: &MultiBudgetEvaluation) -> BTreeMap<String, i64> {
    eval.providers
        .iter()
        .filter(|state| state.max_launches == 0)
        .map(|state| {
            let until = state.wait_until.as_deref().and_then(millis_of);
            (state.provider.clone(), until.unwrap_or(i64::MAX))
        })
        .collect()
}

/// Converts a [`MultiBudgetEvaluation`] into the flat wire [`BudgetState`].
pub fn to_budget_state(eval: &MultiBudgetEvaluation, cfg: &BudgetConfig) -> BudgetState {
    let snap = eval.snapshot.as_ref();
    let utilization_5h = snap
        .and_then(|s| s.five_hour.as_ref())
        .map(|w| w.utilization)
        .unwrap_or(0.0);
    let utilization_7d = snap
        .and_then(|s| s.seven_day.as_ref())
        .map(|w| w.utilization)
        .unwrap_or(0.0);
    let resets_at_5h = snap
        .and_then(|s| s.five_hour.as_ref())
        .and_then(|w| iso_of_millis(w.resets_at_s * MILLIS_PER_SECOND));
    let observed_at = snap.and_then(|s| iso_of_millis(s.observed_at_ms));
    let (verdict, max_launches, base_why) =
        verdict_summary(&eval.verdict, eval.custom_why.as_deref());
    let wait_window = match &eval.verdict {
        Verdict::Wait { window, .. } => Some(*window),
        _ => None,
    };
    let why = match (&eval.fallback_from, &eval.active_provider) {
        (Some(primary), Some(active)) if base_why.is_empty() => {
            format!("bascule → {active} ({primary} saturé)")
        }
        _ => base_why,
    };
    BudgetState {
        verdict: Some(verdict),
        max_launches,
        why,
        utilization_5h,
        utilization_7d,
        limit_5h: cfg.max_utilization_5h,
        limit_7d: cfg.max_utilization_7d,
        reserve_5h: eval.reserve_5h,
        reserve_7d: eval.reserve_7d,
        unreflected: eval.unreflected,
        resets_at_5h,
        wait_window,
        observed_at,
        active_provider: eval.active_provider.clone(),
        fallback_from: eval.fallback_from.clone(),
        providers: eval.providers.clone(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/multi_budget_tests.rs"]
mod tests;

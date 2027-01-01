use crate::flows::registry::WaitProbe;
use crate::models::constants::flow_probes::*;
use crate::models::{ActivityState, ProbeContext, ProbeOutcome};
use aidp_integrations::pr::{PrStatus, ReviewDecision};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Satisfied once review activity went quiet, or at once when approved with a green gate.
pub struct PrReviewsProbe;

impl WaitProbe for PrReviewsProbe {
    fn poll(&self, context: &ProbeContext, _with: &BTreeMap<String, Value>) -> ProbeOutcome {
        let Some(status) = context.pr_status.refresh(&context.key) else {
            return ProbeOutcome::pending(context.last_state.clone());
        };
        let Some(unresolved) = super::pr_threads::actionable_count(&status) else {
            return ProbeOutcome::pending(context.last_state.clone());
        };
        let ids = status.threads.actionable_ids.clone().unwrap_or_default();
        let mut state = ActivityState::from_last(context.last_state.as_ref());
        if unresolved != state.seen || ids != state.thread_ids {
            state.last_event_ms = context.now_ms;
        }
        state.seen = unresolved;
        state.thread_ids = ids;
        state.pending_new = unresolved;
        if unresolved == 0 && approved_and_green(&status) {
            return ProbeOutcome::done(outputs(0, true));
        }
        let quiet = context.now_ms - state.last_event_ms >= REVIEWS_QUIET_MS;
        if state.pending_new > 0 && quiet {
            return ProbeOutcome::done(outputs(state.pending_new, false));
        }
        ProbeOutcome::pending(Some(state.to_value()))
    }
}

fn approved_and_green(status: &PrStatus) -> bool {
    status.review.decision == ReviewDecision::Approved && status.gate.ok
}

fn outputs(new_threads: u64, approved: bool) -> BTreeMap<String, Value> {
    BTreeMap::from([
        (OUTPUT_NEW_THREADS.to_string(), json!(new_threads)),
        (OUTPUT_APPROVED.to_string(), json!(approved)),
    ])
}

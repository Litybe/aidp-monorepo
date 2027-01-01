use crate::flows::registry::WaitProbe;
use crate::models::constants::flow_probes::*;
use crate::models::constants::pr_status_keys::{KEY_CHECKS, KEY_HEAD, KEY_SHA};
use crate::models::{ProbeContext, ProbeOutcome};
use aidp_integrations::pr::{entry_outcome, CheckOutcome};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Satisfied once every check of the current head finished; a PR with no check is satisfied after a short grace.
pub struct PrChecksProbe;

impl WaitProbe for PrChecksProbe {
    fn poll(&self, context: &ProbeContext, with: &BTreeMap<String, Value>) -> ProbeOutcome {
        let Some(status) = context.pr_status.refresh(&context.key) else {
            return ProbeOutcome::pending(None);
        };
        let head_sha = status
            .get(KEY_HEAD)
            .and_then(|head| head.get(KEY_SHA))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let expected = with.get(WITH_HEAD_SHA).and_then(Value::as_str);
        if expected.is_some_and(|sha| sha != head_sha) {
            return ProbeOutcome::pending(None);
        }
        let Some(runs) = status
            .get(KEY_CHECKS)
            .and_then(|checks| checks.get(KEY_RUNS))
            .and_then(Value::as_array)
        else {
            return ProbeOutcome::pending(None);
        };
        if runs.is_empty() && context.now_ms - context.started_ms < CHECKS_NONE_GRACE_MS {
            return ProbeOutcome::pending(None);
        }
        let mut pending = 0u64;
        let mut failing = Vec::new();
        for run in runs {
            match entry_outcome(run) {
                CheckOutcome::Waiting => pending += 1,
                CheckOutcome::Fail => failing.push(run_name(run)),
                CheckOutcome::Pass => {}
            }
        }
        if pending > 0 {
            return ProbeOutcome::pending(None);
        }
        ProbeOutcome::done(BTreeMap::from([
            (OUTPUT_PASSED.to_string(), json!(failing.is_empty())),
            (OUTPUT_FAILING.to_string(), json!(failing)),
            (OUTPUT_HEAD_SHA.to_string(), json!(head_sha)),
            (OUTPUT_PENDING.to_string(), json!(0)),
        ]))
    }
}

fn run_name(run: &Value) -> String {
    run.get(KEY_NAME)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

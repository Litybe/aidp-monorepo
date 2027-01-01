use crate::flows::registry::WaitProbe;
use crate::models::constants::flow_probes::*;
use crate::models::{ProbeContext, ProbeOutcome};
use aidp_flows::models::constants::merge::OUTPUT_HEAD_SHA;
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
        let head_sha = status.head.sha.as_deref().unwrap_or_default();
        let expected = with.get(WITH_HEAD_SHA).and_then(Value::as_str);
        if expected.is_some_and(|sha| sha != head_sha) {
            return ProbeOutcome::pending(None);
        }
        let runs = &status.checks.runs;
        if runs.is_empty() && context.now_ms - context.started_ms < CHECKS_NONE_GRACE_MS {
            return ProbeOutcome::pending(None);
        }
        let mut pending = 0u64;
        let mut failing = Vec::new();
        for run in runs {
            match entry_outcome(run) {
                CheckOutcome::Waiting => pending += 1,
                CheckOutcome::Fail => failing.push(run.name.clone()),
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

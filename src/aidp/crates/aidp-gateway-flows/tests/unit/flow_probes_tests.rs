use crate::flows::registry::{Registry, WaitProbe};
use crate::models::constants::flow_probes::*;
use crate::models::enums::BuiltinProbe;
use crate::models::{PrStatusSource, ProbeContext, ProbeOutcome};
use aidp_integrations::pr::ReviewDecision;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const KEY: &str = "PIXEL-1";
const MINUTE_MS: i64 = 60 * 1000;
const START_MS: i64 = 1_000_000;
const CURRENT_SHA: &str = "head-current";
const OLD_SHA: &str = "head-old";
const STATUS_DOC_REVIEW: &str = "review";
const STATUS_DOC_THREADS: &str = "threads";
const STATUS_DOC_GATE: &str = "gate";

/// Serves a status document the test can change between polls.
struct FakeSource {
    document: Mutex<Value>,
}

impl FakeSource {
    fn new(document: Value) -> Arc<Self> {
        Arc::new(FakeSource {
            document: Mutex::new(document),
        })
    }

    fn set(&self, document: Value) {
        *self.document.lock().unwrap() = document;
    }
}

impl PrStatusSource for FakeSource {
    fn status(&self, _key: &str) -> Option<Value> {
        Some(self.document.lock().unwrap().clone())
    }
}

fn context(source: &Arc<FakeSource>, now_ms: i64, last_state: Option<Value>) -> ProbeContext {
    ProbeContext {
        key: KEY.to_string(),
        now_ms,
        started_ms: START_MS,
        last_state,
        pr_status: source.clone(),
    }
}

fn poll(probe: &dyn WaitProbe, context: &ProbeContext) -> ProbeOutcome {
    probe.poll(context, &BTreeMap::new())
}

fn document(unresolved: u64, decision: ReviewDecision, gate_ok: bool, reviewers: Value) -> Value {
    json!({
        STATUS_DOC_THREADS: { KEY_UNRESOLVED: unresolved, KEY_ACTIONABLE: unresolved },
        STATUS_DOC_REVIEW: { KEY_DECISION: decision, KEY_REVIEWERS: reviewers },
        STATUS_DOC_GATE: { KEY_OK: gate_ok },
    })
}

#[test]
fn flow_probes_registry_holds_all_pr_probes() {
    let registry = Registry::with_builtins();
    for probe in [
        BuiltinProbe::PrReviews,
        BuiltinProbe::PrThreads,
        BuiltinProbe::PrChecks,
    ] {
        assert!(registry.probe(probe.as_str()).is_some());
    }
}

#[test]
fn flow_probes_pr_reviews_two_comments_give_one_satisfaction_after_quiet_period() {
    let probe = super::pr_reviews::PrReviewsProbe;
    let source = FakeSource::new(document(
        1,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let first_at = START_MS;
    let first = poll(&probe, &context(&source, first_at, None));
    assert!(!first.satisfied);

    source.set(document(
        2,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let second_at = first_at + 3 * MINUTE_MS;
    let second = poll(&probe, &context(&source, second_at, first.state));
    assert!(!second.satisfied);

    let ten_after_first = first_at + REVIEWS_QUIET_MS;
    let early = poll(&probe, &context(&source, ten_after_first, second.state));
    assert!(!early.satisfied);

    let ten_after_second = second_at + REVIEWS_QUIET_MS;
    let done = poll(&probe, &context(&source, ten_after_second, early.state));
    assert!(done.satisfied);
    assert_eq!(done.outputs[OUTPUT_NEW_THREADS], json!(2));
    assert_eq!(done.outputs[OUTPUT_APPROVED], json!(false));
}

#[test]
fn flow_probes_pr_reviews_without_activity_never_satisfies() {
    let probe = super::pr_reviews::PrReviewsProbe;
    let source = FakeSource::new(document(
        0,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let outcome = poll(&probe, &context(&source, START_MS + 60 * MINUTE_MS, None));
    assert!(!outcome.satisfied);
}

#[test]
fn flow_probes_pr_reviews_approved_and_green_ends_at_once() {
    let probe = super::pr_reviews::PrReviewsProbe;
    let source = FakeSource::new(document(0, ReviewDecision::Approved, true, json!([])));
    let outcome = poll(&probe, &context(&source, START_MS, None));
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_APPROVED], json!(true));
    assert_eq!(outcome.outputs[OUTPUT_NEW_THREADS], json!(0));
}

#[test]
fn flow_probes_pr_reviews_approved_with_red_gate_keeps_waiting() {
    let probe = super::pr_reviews::PrReviewsProbe;
    let source = FakeSource::new(document(0, ReviewDecision::Approved, false, json!([])));
    let outcome = poll(&probe, &context(&source, START_MS, None));
    assert!(!outcome.satisfied);
}

/// Fresh thread snapshots gate all authors and report a clean PR after handling.
#[test]
fn flow_probes_thread_snapshot_tracks_current_actionable_threads() {
    let source = FakeSource::new(document(
        2,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let probe = super::pr_threads::PrThreadsProbe;
    let first = poll(&probe, &context(&source, START_MS, None));
    assert_eq!(first.outputs[OUTPUT_THREADS], json!(2));
    assert_eq!(first.outputs[OUTPUT_CLEAN], json!(false));
    source.set(document(
        0,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let handled = poll(&probe, &context(&source, START_MS, None));
    assert_eq!(handled.outputs[OUTPUT_THREADS], json!(0));
    assert_eq!(handled.outputs[OUTPUT_CLEAN], json!(true));
}

/// Replies handled during the quiet period are not reported as new work.
#[test]
fn flow_probes_handled_threads_do_not_reappear_after_quiet_period() {
    let source = FakeSource::new(document(
        2,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let probe = super::pr_reviews::PrReviewsProbe;
    let first = poll(&probe, &context(&source, START_MS, None));
    source.set(document(
        0,
        ReviewDecision::ReviewRequired,
        false,
        json!([]),
    ));
    let handled = poll(
        &probe,
        &context(&source, START_MS + REVIEWS_QUIET_MS, first.state),
    );
    assert!(!handled.satisfied);
    let later = poll(
        &probe,
        &context(&source, START_MS + 2 * REVIEWS_QUIET_MS, handled.state),
    );
    assert!(!later.satisfied);
}

/// A same-size new batch restarts the quiet period using comment identities.
#[test]
fn flow_probes_new_reply_identity_restarts_the_quiet_period() {
    let mut status = document(1, ReviewDecision::ReviewRequired, false, json!([]));
    status[KEY_THREADS][KEY_ACTIONABLE_IDS] = json!([OLD_SHA]);
    let source = FakeSource::new(status.clone());
    let probe = super::pr_reviews::PrReviewsProbe;
    let first = poll(&probe, &context(&source, START_MS, None));
    status[KEY_THREADS][KEY_ACTIONABLE_IDS] = json!([CURRENT_SHA]);
    source.set(status);
    let changed = poll(
        &probe,
        &context(&source, START_MS + REVIEWS_QUIET_MS, first.state),
    );
    assert!(!changed.satisfied);
    let quiet = poll(
        &probe,
        &context(&source, START_MS + 2 * REVIEWS_QUIET_MS, changed.state),
    );
    assert!(quiet.satisfied);
    assert_eq!(quiet.outputs[OUTPUT_NEW_THREADS], json!(1));
}

const CHECK_NAME: &str = "build";
const RUN_COMPLETED: &str = "COMPLETED";
const RUN_QUEUED: &str = "QUEUED";
const RUN_IN_PROGRESS: &str = "IN_PROGRESS";
const CONCLUSION_SUCCESS: &str = "SUCCESS";
const CONCLUSION_NEUTRAL: &str = "NEUTRAL";
const CONCLUSION_SKIPPED: &str = "SKIPPED";
const CONCLUSION_FAILURE: &str = "FAILURE";
const CONTEXT_PENDING: &str = "PENDING";
const CONTEXT_EXPECTED: &str = "EXPECTED";
const CONTEXT_SUCCESS: &str = "SUCCESS";
const CONTEXT_ERROR: &str = "ERROR";

fn run(status: &str, conclusion: Option<&str>) -> Value {
    json!({ KEY_NAME: CHECK_NAME, KEY_STATUS: status, KEY_CONCLUSION: conclusion })
}

fn named(name: &str, mut entry: Value) -> Value {
    entry[KEY_NAME] = json!(name);
    entry
}

fn checks_document(sha: &str, runs: Vec<Value>) -> Value {
    json!({ "head": { "sha": sha }, "checks": { KEY_RUNS: runs } })
}

fn checks_poll(
    source: &Arc<FakeSource>,
    now_ms: i64,
    with: &BTreeMap<String, Value>,
) -> ProbeOutcome {
    super::pr_checks::PrChecksProbe.poll(&context(source, now_ms, None), with)
}

#[test]
fn flow_probes_pr_checks_classifies_every_state() {
    use aidp_integrations::pr::{entry_outcome, CheckOutcome};
    for status in [
        RUN_QUEUED,
        RUN_IN_PROGRESS,
        CONTEXT_PENDING,
        CONTEXT_EXPECTED,
    ] {
        assert_eq!(entry_outcome(&run(status, None)), CheckOutcome::Waiting);
    }
    for conclusion in [CONCLUSION_SUCCESS, CONCLUSION_NEUTRAL, CONCLUSION_SKIPPED] {
        assert_eq!(
            entry_outcome(&run(RUN_COMPLETED, Some(conclusion))),
            CheckOutcome::Pass
        );
    }
    assert_eq!(
        entry_outcome(&run(CONTEXT_SUCCESS, None)),
        CheckOutcome::Pass
    );
    assert_eq!(
        entry_outcome(&run(RUN_COMPLETED, Some(CONCLUSION_FAILURE))),
        CheckOutcome::Fail
    );
    assert_eq!(entry_outcome(&run(CONTEXT_ERROR, None)), CheckOutcome::Fail);
}

#[test]
fn flow_probes_pr_checks_pending_run_keeps_waiting() {
    let source = FakeSource::new(checks_document(
        CURRENT_SHA,
        vec![
            run(RUN_COMPLETED, Some(CONCLUSION_SUCCESS)),
            named("lint", run(RUN_IN_PROGRESS, None)),
        ],
    ));
    assert!(!checks_poll(&source, START_MS + 60 * MINUTE_MS, &BTreeMap::new()).satisfied);
}

#[test]
fn flow_probes_pr_checks_failed_run_is_listed() {
    let source = FakeSource::new(checks_document(
        CURRENT_SHA,
        vec![
            run(RUN_COMPLETED, Some(CONCLUSION_SUCCESS)),
            named("lint", run(RUN_COMPLETED, Some(CONCLUSION_FAILURE))),
        ],
    ));
    let outcome = checks_poll(&source, START_MS, &BTreeMap::new());
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_PASSED], json!(false));
    assert_eq!(outcome.outputs[OUTPUT_FAILING], json!(["lint"]));
    assert_eq!(outcome.outputs[OUTPUT_HEAD_SHA], json!(CURRENT_SHA));
    assert_eq!(outcome.outputs[OUTPUT_PENDING], json!(0));
}

#[test]
fn flow_probes_pr_checks_obsolete_head_is_ignored() {
    let source = FakeSource::new(checks_document(
        OLD_SHA,
        vec![run(RUN_COMPLETED, Some(CONCLUSION_SUCCESS))],
    ));
    let with = BTreeMap::from([(WITH_HEAD_SHA.to_string(), json!(CURRENT_SHA))]);
    assert!(!checks_poll(&source, START_MS, &with).satisfied);
    source.set(checks_document(
        CURRENT_SHA,
        vec![run(RUN_COMPLETED, Some(CONCLUSION_SUCCESS))],
    ));
    assert!(checks_poll(&source, START_MS, &with).satisfied);
}

#[test]
fn flow_probes_pr_checks_without_any_check_waits_for_the_grace() {
    let source = FakeSource::new(checks_document(CURRENT_SHA, Vec::new()));
    assert!(
        !checks_poll(
            &source,
            START_MS + CHECKS_NONE_GRACE_MS - 1,
            &BTreeMap::new()
        )
        .satisfied
    );
    let outcome = checks_poll(&source, START_MS + CHECKS_NONE_GRACE_MS, &BTreeMap::new());
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_PASSED], json!(true));
    assert_eq!(outcome.outputs[OUTPUT_FAILING], json!([]));
}

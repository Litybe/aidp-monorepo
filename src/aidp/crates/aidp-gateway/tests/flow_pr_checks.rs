//! The `pr.checks` probe fed by the real status builder from a GraphQL reply the fake `gh` returns.

use aidp_flows::models::constants::merge::OUTPUT_HEAD_SHA;
use aidp_gateway_flows::flows::registry::Registry;
use aidp_gateway_flows::models::constants::flow_probes::{
    OUTPUT_FAILING, OUTPUT_PASSED, OUTPUT_PENDING,
};
use aidp_gateway_flows::models::{PrStatusSource, ProbeContext};
use aidp_integrations::pr::{build_status, BranchRules, PrStatus};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const KEY: &str = "PIXEL-1";
const REPO: &str = "o/r";
const PROBE: &str = "pr.checks";
const HEAD_SHA: &str = "0123abcd0123abcd0123abcd0123abcd0123abcd";
const STARTED_MS: i64 = 1_000_000;
const READ_AT: &str = "2026-01-01T00:00:00Z";

struct GhReply {
    rollup: Mutex<Value>,
}

impl PrStatusSource for GhReply {
    fn status(&self, _key: &str) -> Option<PrStatus> {
        let rollup = self.rollup.lock().unwrap().clone();
        let data = json!({
            "viewer": { "login": "bot" },
            "repository": { "pullRequest": {
                "number": 7, "state": "OPEN", "headRefOid": HEAD_SHA, "headRefName": "feat",
                "baseRefName": "main", "isDraft": false,
                "commits": { "nodes": [{ "commit": { "statusCheckRollup": rollup } }] },
                "reviewThreads": { "pageInfo": { "hasNextPage": false }, "nodes": [] },
            } },
        });
        let rules = BranchRules {
            require_thread_resolution: false,
            required_approving_review_count: 0,
            degraded: false,
        };
        build_status(REPO, &data, None, rules, READ_AT.to_string())
    }
}

fn rollup(nodes: Value) -> Value {
    json!({ "contexts": { "nodes": nodes } })
}

fn check_run(name: &str, status: &str, conclusion: Value) -> Value {
    json!({ "__typename": "CheckRun", "name": name, "status": status,
            "conclusion": conclusion, "detailsUrl": "https://ci", "startedAt": "2026-01-01T00:00:00Z" })
}

fn poll(source: &Arc<GhReply>, now_ms: i64) -> aidp_gateway_flows::models::ProbeOutcome {
    let registry = Registry::with_builtins();
    let probe = registry.probe(PROBE).expect("pr.checks is registered");
    let context = ProbeContext {
        key: KEY.to_string(),
        now_ms,
        started_ms: STARTED_MS,
        last_state: None,
        pr_status: source.clone(),
    };
    probe.poll(&context, &BTreeMap::new())
}

#[test]
fn flow_pr_checks_pending_then_satisfied_passed() {
    let source = Arc::new(GhReply {
        rollup: Mutex::new(rollup(json!([
            check_run("build", "COMPLETED", json!("SUCCESS")),
            check_run("test", "IN_PROGRESS", Value::Null),
        ]))),
    });
    assert!(!poll(&source, STARTED_MS).satisfied);
    *source.rollup.lock().unwrap() = rollup(json!([
        check_run("build", "COMPLETED", json!("SUCCESS")),
        check_run("test", "COMPLETED", json!("SKIPPED")),
    ]));
    let outcome = poll(&source, STARTED_MS);
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_PASSED], json!(true));
    assert_eq!(outcome.outputs[OUTPUT_FAILING], json!([]));
    assert_eq!(outcome.outputs[OUTPUT_HEAD_SHA], json!(HEAD_SHA));
    assert_eq!(outcome.outputs[OUTPUT_PENDING], json!(0));
}

#[test]
fn flow_pr_checks_satisfied_failed_lists_failing_names() {
    let source = Arc::new(GhReply {
        rollup: Mutex::new(rollup(json!([
            check_run("build", "COMPLETED", json!("SUCCESS")),
            check_run("test", "COMPLETED", json!("FAILURE")),
            json!({ "__typename": "StatusContext", "context": "ci/legacy", "state": "ERROR" }),
        ]))),
    });
    let outcome = poll(&source, STARTED_MS);
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_PASSED], json!(false));
    assert_eq!(
        outcome.outputs[OUTPUT_FAILING],
        json!(["test", "ci/legacy"])
    );
}

#[test]
fn flow_pr_checks_in_progress_with_success_conclusion_passes() {
    let source = Arc::new(GhReply {
        rollup: Mutex::new(rollup(json!([check_run(
            "build",
            "IN_PROGRESS",
            json!("SUCCESS")
        )]))),
    });
    let outcome = poll(&source, STARTED_MS);
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_PASSED], json!(true));
}

#[test]
fn flow_pr_checks_in_progress_with_failure_conclusion_fails() {
    let source = Arc::new(GhReply {
        rollup: Mutex::new(rollup(json!([check_run(
            "build",
            "IN_PROGRESS",
            json!("FAILURE")
        )]))),
    });
    let outcome = poll(&source, STARTED_MS);
    assert!(outcome.satisfied);
    assert_eq!(outcome.outputs[OUTPUT_PASSED], json!(false));
    assert_eq!(outcome.outputs[OUTPUT_FAILING], json!(["build"]));
}

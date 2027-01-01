//! End-to-end tests for typed errors: `aidp validate` names the malformed
//! file, and a broken composite child names both the stage and the child
//! file. Two non-regression checks close the suite: `aidp gateway status`
//! against an unreachable daemon, and an illegal ticket transition leaving
//! the board untouched.

use crate::common;
use common::*;
use std::fs;
use std::path::Path;

const BROKEN_YAML: &str = "broken.yaml";
const PARENT_YAML: &str = "parent.yaml";
const KID_YAML: &str = "kid.yaml";

const VALIDATE_CMD: &str = "validate";
const STATUS_OP: &str = "status";
const GATEWAY_CMD: &str = "gateway";
const TICKET_CMD: &str = "ticket";
const URL_FLAG: &str = "--url";
const DEAD_URL: &str = "http://127.0.0.1:1";
const VAULT_FLAG: &str = "--vault";
const NEW_STATUS: &str = "blocked";

const GATEWAY_UNREACHABLE_FRAGMENT: &str = "gateway unreachable";
const GATEWAY_SERVE_HINT_FRAGMENT: &str = "aidp gateway serve";
const NOT_A_LEGAL_TRANSITION_FRAGMENT: &str = "not a legal transition";

fn fixtures_dir() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/typed_errors"
    ))
}

/// Scenario 1: a mis-indented stage field fails YAML parsing, and `aidp
/// validate` names the offending file rather than the raw serde message.
#[test]
fn validate_names_the_malformed_file() {
    let ws = workspace();
    let target = fixtures_dir().join(BROKEN_YAML);

    let mut cmd = aidp(&ws);
    cmd.arg(VALIDATE_CMD).arg(&target);
    let output = cmd.output().expect("running aidp validate should succeed");

    assert_eq!(
        output.status.code(),
        Some(1),
        "a malformed pipeline should exit 1"
    );
    let stderr = output.stderr_text();
    assert!(
        stderr.contains(BROKEN_YAML),
        "stderr should name the malformed file, got: {stderr}"
    );
}

/// Scenario 2: a composite stage whose `uses:` child is itself malformed
/// fails at composition time, naming both the parent stage and the child
/// file the `uses:` reference resolved to.
#[test]
fn validate_names_the_composite_stage_and_child_file_on_a_broken_uses() {
    let ws = workspace();
    let target = fixtures_dir().join(PARENT_YAML);

    let mut cmd = aidp(&ws);
    cmd.arg(VALIDATE_CMD).arg(&target);
    let output = cmd.output().expect("running aidp validate should succeed");

    assert_eq!(
        output.status.code(),
        Some(1),
        "a pipeline composing a broken child should exit 1"
    );
    let stderr = output.stderr_text();
    assert!(
        stderr.contains("child_stage"),
        "stderr should name the composite stage, got: {stderr}"
    );
    assert!(
        stderr.contains(KID_YAML),
        "stderr should name the resolved child file, got: {stderr}"
    );
}

/// Non-regression: `aidp gateway status` against a port nothing listens on
/// fails with the client's diagnostic message, naming both the failure and
/// the remedy command.
#[test]
fn gateway_status_names_the_unreachable_daemon_and_the_remedy() {
    let ws = workspace();

    let mut cmd = aidp(&ws);
    cmd.arg(GATEWAY_CMD).arg(STATUS_OP);
    let output = cmd
        .output()
        .expect("running aidp gateway status should succeed");

    assert_eq!(
        output.status.code(),
        Some(1),
        "gateway status with no daemon running should exit 1"
    );
    let stderr = output.stderr_text();
    assert!(
        stderr.contains(GATEWAY_UNREACHABLE_FRAGMENT),
        "stderr should name the unreachable gateway, got: {stderr}"
    );
    assert!(
        stderr.contains(GATEWAY_SERVE_HINT_FRAGMENT),
        "stderr should point at `aidp gateway serve`, got: {stderr}"
    );
}

/// The daemon verbs of `aidp ticket` exit 5 on an unreachable daemon, as `aidp flow` does.
#[test]
fn ticket_daemon_verbs_exit_upstream_failure_on_an_unreachable_daemon() {
    let ws = workspace();
    let verbs: [&[&str]; 4] = [
        &["start", "LOC-1"],
        &["adopt", "LOC-1", "--pr", "7"],
        &["dispatch"],
        &["budget"],
    ];

    for verb in verbs {
        let output = aidp(&ws)
            .arg(TICKET_CMD)
            .args(verb)
            .args([URL_FLAG, DEAD_URL])
            .output()
            .expect("running aidp ticket should succeed");

        assert_eq!(output.status.code(), Some(5), "ticket {verb:?}");
        let stderr = output.stderr_text();
        assert!(
            stderr.contains(GATEWAY_UNREACHABLE_FRAGMENT),
            "ticket {verb:?}, got: {stderr}"
        );
    }
}

/// Non-regression: an illegal ticket status transition is refused and
/// leaves the ticket unchanged.
#[test]
fn illegal_ticket_transition_is_refused_and_leaves_the_ticket_unchanged() {
    let ws = workspace();

    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("creating the demo service dir should succeed");

    seed_ticket(
        &ws,
        "LOC-1",
        "demo",
        aidp_tickets::model::Status::Done,
        "Body\n",
    );
    let state_of = || {
        let (ticket, body, _) = ticket_store(&ws).get("LOC-1").unwrap();
        format!("{ticket:?}|{body}")
    };
    let snapshot_before = state_of();

    let mut cmd = aidp(&ws);
    cmd.arg(TICKET_CMD)
        .arg(VAULT_FLAG)
        .arg(ws.child("vault"))
        .arg(STATUS_OP)
        .arg("LOC-1")
        .arg(NEW_STATUS);
    let output = cmd
        .output()
        .expect("running aidp ticket status should succeed");

    assert_eq!(
        output.status.code(),
        Some(4),
        "an illegal target status is a policy refusal"
    );
    let stderr = output.stderr_text();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stderr.contains(NOT_A_LEGAL_TRANSITION_FRAGMENT)
            || stdout.contains(NOT_A_LEGAL_TRANSITION_FRAGMENT),
        "output should mention 'not a legal transition', got stdout: {stdout}, stderr: {stderr}"
    );

    let snapshot_after = state_of();
    assert_eq!(
        snapshot_before, snapshot_after,
        "a refused transition should not modify the ticket"
    );
}

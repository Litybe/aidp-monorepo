//! `aidp state import`: lists the legacy imports that were given up; `--retry` forgets them.

use crate::common;
use aidp_testkit::temp_workspace::TempWorkspace;

const KIND: &str = "runs:/vault/Pipelines";

fn run(ws: &TempWorkspace, extra: &[&str]) -> std::process::Output {
    let mut command = common::aidp(ws);
    command
        .args(["state", "import", "--state-dir"])
        .arg(ws.child("state"));
    command.args(extra);
    command.output().expect("state import runs")
}

#[test]
fn it_lists_the_given_up_imports_and_retry_forgets_them() {
    let ws = TempWorkspace::new("state-import-cli");
    let database = aidp_state::db::StateDb::open_in(&ws.child("state")).unwrap();
    for _ in 0..aidp_state::models::constants::import_state::FAILURE_LIMIT {
        aidp_state::import_state::note_failure(&database, KIND, "disk full", &[]).unwrap();
    }
    drop(database);

    let listed = run(&ws, &[]);
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(report["given_up"][0]["kind"], KIND);
    assert_eq!(report["cleared"], 0);

    let retried = run(&ws, &["--retry"]);
    assert!(
        retried.status.success(),
        "{}",
        String::from_utf8_lossy(&retried.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&retried.stdout).unwrap();
    assert_eq!(report["cleared"], 1);
    let database = aidp_state::db::StateDb::open_in(&ws.child("state")).unwrap();
    assert!(aidp_state::import_state::failures(&database)
        .unwrap()
        .is_empty());
}

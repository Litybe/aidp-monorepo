//! `aidp vault archive-legacy`: a dry run by default, `--apply` moves, the two flags exclude each other.

use crate::common;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::fs;

const COMMAND: [&str; 2] = ["vault", "archive-legacy"];
const COUNTER_FILE: &str = "TODO/.state/counter.json";
const NOTE_FILE: &str = "Pipelines/game/GH-1/analysis.md";
const ARCHIVE_DIR: &str = "legacy-archive";
const MANIFEST_FILE: &str = "manifest.json";
const USAGE_EXIT_CODE: i32 = 7;
const POLICY_REFUSAL_EXIT_CODE: i32 = 4;
const JOURNAL_FILE: &str = "TODO/.state/ticket-events.jsonl";
const UNDECODABLE_LINE: &str = "not json at all\n";

struct Fixture {
    ws: TempWorkspace,
}

impl Fixture {
    fn new(tag: &str) -> Fixture {
        let ws = TempWorkspace::new(tag);
        let fixture = Fixture { ws };
        drop(aidp_state::db::StateDb::open_in(&fixture.state()).unwrap());
        fs::create_dir_all(fixture.vault().join("TODO/.state")).unwrap();
        fs::write(fixture.vault().join(COUNTER_FILE), "{\"last\": 3}").unwrap();
        fs::create_dir_all(fixture.vault().join("Pipelines/game/GH-1")).unwrap();
        fs::write(fixture.vault().join(NOTE_FILE), "# Analysis\n").unwrap();
        fixture
    }

    fn vault(&self) -> std::path::PathBuf {
        self.ws.child("vault")
    }

    fn state(&self) -> std::path::PathBuf {
        self.ws.child("state")
    }

    fn run(&self, extra: &[&str]) -> std::process::Output {
        let mut command = common::aidp(&self.ws);
        command.args(COMMAND).arg("--state-dir").arg(self.state());
        command.args(extra);
        command.output().expect("archive-legacy runs")
    }
}

#[test]
fn it_dry_run_is_the_default_and_moves_nothing() {
    let fixture = Fixture::new("archive-cli-dry");
    let output = fixture.run(&[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["applied"], false);
    assert_eq!(report["totals"][0]["category"], "todo");
    assert!(fixture.vault().join(COUNTER_FILE).is_file());
    assert!(!fixture.state().join(ARCHIVE_DIR).exists());
}

#[test]
fn it_apply_moves_the_legacy_files_and_keeps_the_documents() {
    let fixture = Fixture::new("archive-cli-apply");
    let output = fixture.run(&["--apply"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["applied"], true);
    let archive = std::path::PathBuf::from(report["archive_dir"].as_str().unwrap());
    assert!(archive.join(COUNTER_FILE).is_file());
    assert!(archive.join(MANIFEST_FILE).is_file());
    assert!(!fixture.vault().join("TODO").exists());
    assert!(fixture.vault().join(NOTE_FILE).is_file());

    let again = fixture.run(&["--apply", "--format", "text"]);
    assert!(again.status.success());
    assert!(String::from_utf8_lossy(&again.stdout).contains("nothing to archive"));
    assert_eq!(
        fs::read_dir(fixture.state().join(ARCHIVE_DIR))
            .unwrap()
            .count(),
        1
    );
}

#[test]
fn it_apply_and_dry_run_exclude_each_other() {
    let fixture = Fixture::new("archive-cli-conflict");
    let output = fixture.run(&["--apply", "--dry-run"]);
    assert_eq!(output.status.code(), Some(USAGE_EXIT_CODE));
    assert!(fixture.vault().join(COUNTER_FILE).is_file());
}

#[test]
fn it_apply_exits_with_a_policy_refusal_when_a_category_is_blocked() {
    let fixture = Fixture::new("archive-cli-blocked");
    fs::write(fixture.vault().join(JOURNAL_FILE), UNDECODABLE_LINE).unwrap();

    let dry = fixture.run(&[]);
    assert_eq!(dry.status.code(), Some(0));
    let dry_report: serde_json::Value = serde_json::from_slice(&dry.stdout).unwrap();
    assert_eq!(dry_report["blocked"].as_array().unwrap().len(), 1);

    let applied = fixture.run(&["--apply"]);
    assert_eq!(applied.status.code(), Some(POLICY_REFUSAL_EXIT_CODE));
    let report: serde_json::Value = serde_json::from_slice(&applied.stdout).unwrap();
    assert_eq!(report["blocked"].as_array().unwrap().len(), 1);
    assert!(fixture.vault().join(COUNTER_FILE).is_file());
    assert!(!fixture.state().join(ARCHIVE_DIR).exists());

    let forced = fixture.run(&["--apply", "--force"]);
    assert_eq!(forced.status.code(), Some(0));
    assert!(!fixture.vault().join("TODO").exists());
}

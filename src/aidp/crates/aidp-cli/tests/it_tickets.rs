//! Characterization test that freezes the `aidp ticket` command lifecycle:
//! creation, status transitions, rendering, plan dispatch decisions, and index generation.
//!
//! Each test is independent and covers one aspect of the ticket system's contract:
//! - Scenario 1: unknown service rejection (both stdout JSON and stderr text)
//! - Scenario 2: render yields exact body content after frontmatter
//! - Scenario 3: illegal transitions are rejected without side effects
//! - Scenario 4: unknown status is rejected (distinct from illegal transition error)
//! - Scenario 5: transition journal format (from/to/actor/reason projection)
//! - Scenario 6: plan command yields launches and skipped reasons in both formats
//! - Scenario 7: reindex regenerates board and service indexes with correct sections

use crate::common;
use common::*;
use std::fs;

/// The stored ticket, its text and the journal length: everything a refused command must leave alone.
fn ticket_state(ws: &aidp_testkit::temp_workspace::TempWorkspace) -> String {
    let store = ticket_store(ws);
    let (ticket, body, _) = store.get("LOC-1").expect("LOC-1 exists");
    let journal = aidp_tickets::ledger::read(&ws.child("vault"), None, 1000);
    format!("{ticket:?}|{body}|{}", journal.len())
}

/// Scenario 1: `aidp ticket new --service <unknown>` is rejected on stderr only.
/// The command's own `run()` doc states the error is returned unrendered so
/// `aidp-cli`'s `main` is the sole place that prints it, on stderr — stdout
/// carries nothing for a failed command.
#[test]
fn new_rejects_an_unknown_service_on_stderr_only() {
    let ws = workspace();

    // Do NOT seed the vault with the "nope" service
    fs::create_dir_all(ws.child("vault")).expect("Failed to create vault");

    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("new")
        .arg("--service")
        .arg("nope")
        .arg("--summary")
        .arg("This should fail");

    let output = cmd.output().expect("Failed to run ticket new");
    assert_eq!(
        output.status.code(),
        Some(1),
        "ticket new: unknown service should exit 1"
    );

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout_str.is_empty(),
        "stdout should be empty on failure, got: {}",
        stdout_str
    );

    let stderr_str = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr_str.starts_with("Error: unknown service "),
        "stderr should start with 'Error: unknown service ', got: {}",
        stderr_str
    );
    assert!(
        stderr_str.contains("pass --allow-unknown-service to bypass"),
        "stderr should contain the bypass instruction, got: {}",
        stderr_str
    );
}

/// Scenario 2: `aidp ticket render <KEY>` outputs exactly the body content after frontmatter,
/// with exactly one trailing newline, containing neither `aidp:` nor `status:`.
#[test]
fn render_prints_the_raw_body_byte_for_byte() {
    let ws = workspace();

    // Create the vault and demo service
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");

    // Create LOC-1 with a known body
    seed_ticket(
        &ws,
        "LOC-1",
        "demo",
        aidp_tickets::model::Status::Todo,
        "This is the ticket body.\n\nIt can have multiple lines.\n",
    );

    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("render")
        .arg("LOC-1");

    let output = cmd.output().expect("Failed to run ticket render");
    assert_eq!(
        output.status.code(),
        Some(0),
        "ticket render: should exit 0"
    );

    let expected_body = "This is the ticket body.\n\nIt can have multiple lines.\n";

    assert_eq!(
        output.stdout,
        expected_body.as_bytes(),
        "render output should be exact body content with one trailing newline"
    );

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout_str.contains("aidp:"),
        "render should not include frontmatter fields"
    );
    assert!(
        !stdout_str.contains("status:"),
        "render should not include status field"
    );
}

/// Scenario 3: Illegal status transition (from todo to done, which is not in the matrix)
/// is rejected without any state changes. Asserts snapshot before and after are identical.
#[test]
fn an_illegal_transition_leaves_no_trace_on_disk() {
    let ws = workspace();

    // Create the vault and demo service
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");

    // Create LOC-1
    seed_ticket(
        &ws,
        "LOC-1",
        "demo",
        aidp_tickets::model::Status::Todo,
        "Body
",
    );
    let snapshot_before = ticket_state(&ws);

    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("status")
        .arg("LOC-1")
        .arg("done");

    let output = cmd.output().expect("Failed to run ticket status");
    assert_eq!(
        output.status.code(),
        Some(4),
        "illegal transition should exit 4 (policy refusal)"
    );

    let stderr_str = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr_str.contains("not a legal transition"),
        "error message should mention 'not a legal transition'"
    );
    assert!(
        stderr_str.contains("from `todo` the allowed targets are"),
        "error message should list allowed targets with backticks"
    );

    // Take snapshot after the transition
    let snapshot_after = ticket_state(&ws);

    // Assert they are identical
    assert_eq!(
        snapshot_before, snapshot_after,
        "illegal transition should not modify any files on disk"
    );
}

/// Scenario 4: Unknown status is rejected with a distinct error message
/// (different from "not a legal transition"). Snapshot before/after must be identical.
#[test]
fn an_unknown_status_is_refused_by_the_parser_not_the_matrix() {
    let ws = workspace();

    // Create the vault and demo service
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");

    // Create LOC-1
    seed_ticket(
        &ws,
        "LOC-1",
        "demo",
        aidp_tickets::model::Status::Todo,
        "Body
",
    );
    let snapshot_before = ticket_state(&ws);

    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("status")
        .arg("LOC-1")
        .arg("zzz");

    let output = cmd.output().expect("Failed to run ticket status");
    assert_eq!(
        output.status.code(),
        Some(aidp_core::models::enums::exit_status::ExitStatus::Usage.code() as i32),
        "unknown status should be refused by clap with the usage exit code"
    );

    let stderr_str = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr_str.contains("invalid value 'zzz'"),
        "error message should name the invalid value"
    );
    assert!(
        stderr_str.contains(
            "[possible values: todo, queued, in-progress, in-review, done, blocked, cancelled]"
        ),
        "error message should list the possible values"
    );
    assert!(
        !stderr_str.contains("not a legal transition"),
        "error message should NOT mention 'not a legal transition' for an unknown status"
    );

    // Take snapshot after the transition attempt
    let snapshot_after = ticket_state(&ws);

    // Assert they are identical
    assert_eq!(
        snapshot_before, snapshot_after,
        "unknown status should not modify any files on disk"
    );
}

/// Scenario 5: Transition journal format projection.
/// Create LOC-1, move it to in-progress with a reason, then read the ledger in json-compact format.
/// Assert the projection (from, to, actor, reason) matches expected values.
#[test]
fn the_ledger_projects_an_assertable_sequence() {
    let ws = workspace();

    // Create the vault and demo service
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");

    // Create LOC-1
    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("new")
        .arg("--service")
        .arg("demo")
        .arg("--summary")
        .arg("Ledger test");

    let output = cmd.output().expect("Failed to run ticket new");
    assert_eq!(output.status.code(), Some(0), "ticket new should succeed");

    // Parse the key from the JSON output
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("ticket new output should be JSON");
    let key = parsed["key"]
        .as_str()
        .expect("ticket new should output a key field");

    // Move to in-progress with a reason
    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("status")
        .arg(key)
        .arg("in-progress")
        .arg("--reason")
        .arg("go");

    let output = cmd.output().expect("Failed to run ticket status");
    assert_eq!(
        output.status.code(),
        Some(0),
        "transition to in-progress should succeed"
    );

    // Read the log in json-compact format
    let mut cmd = aidp(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("log")
        .arg(key)
        .arg("--format")
        .arg("json-compact");

    let output = cmd.output().expect("Failed to run ticket log");
    assert_eq!(output.status.code(), Some(0), "ticket log should succeed");

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout_str).expect("log output should be valid JSON");

    assert!(parsed.is_array(), "log output should be a JSON array");

    let events = parsed.as_array().unwrap();
    assert_eq!(
        events.len(),
        2,
        "should have exactly 2 events: create + transition"
    );

    // Event 0: creation
    // from and reason are omitted when null (skip_serializing_if)
    let e0 = &events[0];
    assert!(
        e0.get("from").is_none(),
        "from field should be absent on creation event (skip_serializing_if)"
    );
    assert_eq!(e0["to"].as_str().unwrap(), "todo");
    assert_eq!(e0["actor"].as_str().unwrap(), "cli");
    assert!(
        e0.get("reason").is_none(),
        "reason field should be absent on creation event (skip_serializing_if)"
    );

    // Event 1: transition
    let e1 = &events[1];
    assert_eq!(
        e1["from"].as_str().unwrap(),
        "todo",
        "from should be the previous status"
    );
    assert_eq!(
        e1["to"].as_str().unwrap(),
        "in-progress",
        "to should be the new status"
    );
    assert_eq!(
        e1["actor"].as_str().unwrap(),
        "human",
        "actor should be human for CLI status command"
    );
    assert_eq!(
        e1["reason"].as_str().unwrap(),
        "go",
        "reason should be the provided reason"
    );

    // Never assert ts (nanosecond precision, non-deterministic)
}

/// Scenario 6: `aidp ticket plan` with json-compact and text formats.
/// Create two tickets: one without template (skipped), one with template (launched).
/// Check that plan yields launches and skipped arrays with both vocabularies (camelCase in JSON, kebab in text).
#[test]
fn plan_exposes_both_skip_vocabularies_and_a_non_empty_launches() {
    let ws = workspace();

    // Create the vault and demo service
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");

    // Create LOC-1 without template (will be skipped)
    let mut cmd = aidp_with_fixture_skill(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("new")
        .arg("--service")
        .arg("demo")
        .arg("--summary")
        .arg("No template");

    let output = cmd.output().expect("Failed to run ticket new for LOC-1");
    assert_eq!(
        output.status.code(),
        Some(0),
        "ticket new LOC-1 should succeed"
    );

    // Create LOC-2 with template (will be launched)
    let mut cmd = aidp_with_fixture_skill(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("new")
        .arg("--service")
        .arg("demo")
        .arg("--summary")
        .arg("With template")
        .arg("--template")
        .arg("dev-aidp");

    let output = cmd.output().expect("Failed to run ticket new for LOC-2");
    assert_eq!(
        output.status.code(),
        Some(0),
        "ticket new LOC-2 should succeed"
    );

    // Plan with json-compact format
    let mut cmd = aidp_with_fixture_skill(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("plan")
        .arg("--format")
        .arg("json-compact");

    let output = cmd.output().expect("Failed to run ticket plan");
    assert_eq!(output.status.code(), Some(0), "ticket plan should succeed");

    let stdout_str = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout_str).expect("plan output should be valid JSON");

    // Check launches and skipped arrays exist
    let launches = parsed["launches"]
        .as_array()
        .expect("launches should be an array");
    let skipped = parsed["skipped"]
        .as_array()
        .expect("skipped should be an array");

    // At least one launch must be present (explicit acceptance criterion)
    assert!(
        !launches.is_empty(),
        "launches must have length >= 1 (contains LOC-2 with template)"
    );

    // Check that LOC-2 is in launches with template dev-aidp
    let loc2_launch = launches
        .iter()
        .find(|l| l.get("key").and_then(|k| k.as_str()) == Some("LOC-2"))
        .expect("LOC-2 should be in launches");

    assert_eq!(
        loc2_launch["template"].as_str().unwrap(),
        "dev-aidp",
        "LOC-2 should have template dev-aidp"
    );
    assert!(
        loc2_launch.get("demand").is_some(),
        "launch should have demand object"
    );
    assert!(
        loc2_launch["demand"].get("prompt").is_some(),
        "demand should have prompt field"
    );

    // Check that LOC-1 is in skipped with noTemplate (camelCase in JSON)
    let loc1_skip = skipped
        .iter()
        .find(|s| s.get(0).and_then(|k| k.as_str()) == Some("LOC-1"))
        .expect("LOC-1 should be in skipped");

    assert_eq!(
        loc1_skip[1].as_str().unwrap(),
        "noTemplate",
        "LOC-1 skip reason should be 'noTemplate' (camelCase in JSON)"
    );

    // FROZEN BY DESIGN: two vocabularies for one concept, camelCase in JSON, kebab in text

    // Plan with text format
    let mut cmd = aidp_with_fixture_skill(&ws);
    cmd.arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("plan")
        .arg("--format")
        .arg("text");

    let output = cmd
        .output()
        .expect("Failed to run ticket plan --format text");
    assert_eq!(
        output.status.code(),
        Some(0),
        "ticket plan --format text should succeed"
    );

    let stdout_str = String::from_utf8_lossy(&output.stdout);

    // In text format, LOC-1 line should be "LOC-1" + TAB + "no-template" (kebab-case)
    let loc1_line = stdout_str
        .lines()
        .find(|line| line.starts_with("LOC-1"))
        .expect("LOC-1 should appear in text output");

    let parts: Vec<&str> = loc1_line.split('\t').collect();
    assert_eq!(
        parts.len(),
        2,
        "LOC-1 line should have exactly 2 tab-separated parts"
    );
    assert_eq!(parts[0], "LOC-1");
    assert_eq!(
        parts[1], "no-template",
        "skip reason should be 'no-template' (kebab-case in text)"
    );
}

/// Scenario 7: `aidp ticket archive` archives nothing fresh and writes no board into the vault.
#[test]
fn archive_reports_a_count_and_writes_nothing_to_the_vault() {
    let ws = workspace();
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");

    for i in 1..=3 {
        let output = aidp(&ws)
            .arg("ticket")
            .arg("--vault")
            .arg(ws.child("vault"))
            .arg("new")
            .arg("--service")
            .arg("demo")
            .arg("--summary")
            .arg(format!("Test ticket {i}"))
            .output()
            .expect("Failed to create a ticket");
        assert_eq!(output.status.code(), Some(0));
    }

    let output = aidp(&ws)
        .arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("archive")
        .output()
        .expect("Failed to run ticket archive");

    assert_eq!(output.status.code(), Some(0));
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("archive output should be valid JSON");
    assert_eq!(parsed["archived"].as_i64(), Some(0));
    assert!(!ws.child("vault").join("TODO").exists());
}

/// The CLI process and an in-process store handle on the same database see each other's writes.
#[test]
fn the_cli_and_a_daemon_side_handle_see_each_others_writes() {
    let ws = workspace();
    let demo_dir = ws.child("vault").join("Pipelines").join("demo");
    fs::create_dir_all(&demo_dir).expect("Failed to create demo service");
    let store = ticket_store(&ws);
    seed_ticket(
        &ws,
        "LOC-1",
        "demo",
        aidp_tickets::model::Status::Todo,
        "Body\n",
    );

    let output = aidp(&ws)
        .args(["ticket", "status", "LOC-1", "queued", "--vault"])
        .arg(ws.child("vault"))
        .output()
        .expect("Failed to run ticket status");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        store.get("LOC-1").unwrap().0.status,
        aidp_tickets::model::Status::Queued
    );

    let mut ticket = store.get("LOC-1").unwrap().0;
    ticket.summary = "from the daemon".to_string();
    store
        .save(&mut ticket, "Body\n", &serde_yaml::Mapping::new())
        .unwrap();
    let shown = aidp(&ws)
        .args(["ticket", "show", "LOC-1", "--vault"])
        .arg(ws.child("vault"))
        .output()
        .expect("Failed to run ticket show");
    assert!(String::from_utf8_lossy(&shown.stdout).contains("from the daemon"));
}

/// `ticket edit --body-file` replaces the stored text and `render` returns it.
#[test]
fn edit_replaces_the_ticket_text_from_a_file() {
    let ws = workspace();
    fs::create_dir_all(ws.child("vault").join("Pipelines").join("demo")).unwrap();
    seed_ticket(
        &ws,
        "LOC-1",
        "demo",
        aidp_tickets::model::Status::Todo,
        "old\n",
    );
    let file = ws.child("new-body.md");
    fs::write(&file, "new text\n\n## Notes locales\nkept\n").unwrap();

    let output = aidp(&ws)
        .args(["ticket", "edit", "LOC-1", "--vault"])
        .arg(ws.child("vault"))
        .arg("--body-file")
        .arg(&file)
        .output()
        .expect("Failed to run ticket edit");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        ticket_store(&ws).get("LOC-1").unwrap().1,
        "new text\n\n## Notes locales\nkept\n"
    );
}

/// The checkpoint that ends every command of the binary leaves no write-ahead log behind.
#[test]
fn a_command_that_wrote_checkpoints_the_state_database() {
    let ws = workspace();
    fs::create_dir_all(ws.child("vault").join("Pipelines").join("demo")).expect("service");
    let output = aidp(&ws)
        .arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("new")
        .arg("--service")
        .arg("demo")
        .arg("--summary")
        .arg("Checkpoint test")
        .output()
        .expect("run ticket new");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    aidp_state::db::checkpoint_written_databases(std::time::Duration::from_millis(250)).unwrap();
    let wal = gateway_dir(&ws).join("state.db-wal");
    let length = fs::metadata(&wal).map_or(0, |metadata| metadata.len());
    assert_eq!(length, 0, "{} is not empty", wal.display());
}

/// `--limit N` keeps the N most recent events and lists them oldest first.
#[test]
fn log_limit_keeps_the_newest_events_and_lists_them_oldest_first() {
    let ws = workspace();
    fs::create_dir_all(ws.child("vault").join("Pipelines").join("demo")).expect("service");
    for summary in ["first", "second", "third", "fourth"] {
        let output = aidp(&ws)
            .arg("ticket")
            .arg("--vault")
            .arg(ws.child("vault"))
            .arg("new")
            .arg("--service")
            .arg("demo")
            .arg("--summary")
            .arg(summary)
            .output()
            .expect("run ticket new");
        assert_eq!(output.status.code(), Some(0), "{output:?}");
    }
    let output = aidp(&ws)
        .arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("log")
        .arg("--limit")
        .arg("2")
        .arg("--format")
        .arg("json-compact")
        .output()
        .expect("run ticket log");
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let events: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON log");
    let keys: Vec<&str> = events
        .as_array()
        .expect("an array")
        .iter()
        .map(|event| event["key"].as_str().expect("a key"))
        .collect();
    assert_eq!(keys.len(), 2, "{keys:?}");
    let all = aidp(&ws)
        .arg("ticket")
        .arg("--vault")
        .arg(ws.child("vault"))
        .arg("log")
        .arg("--format")
        .arg("json-compact")
        .output()
        .expect("run ticket log");
    let all: serde_json::Value = serde_json::from_slice(&all.stdout).expect("JSON log");
    let all_keys: Vec<&str> = all
        .as_array()
        .expect("an array")
        .iter()
        .map(|event| event["key"].as_str().expect("a key"))
        .collect();
    assert_eq!(all_keys.len(), 4, "{all_keys:?}");
    assert_eq!(keys, all_keys[2..], "the two newest, oldest first");
}

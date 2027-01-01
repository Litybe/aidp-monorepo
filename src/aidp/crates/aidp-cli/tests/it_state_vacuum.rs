//! `aidp state vacuum`: compacts the database, keeps every link to a cold row, and refuses while a daemon holds it.

use crate::common;
use aidp_testkit::temp_workspace::TempWorkspace;

const SEED_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, summary, data, created_at_ms, updated_at_ms) VALUES (?1, 's', 'todo', 'local', 'Task', 2, 'sum', '{}', 1, 1)";
const SEED_TICKET_COLD: &str =
    "INSERT INTO ticket_cold (ticket, body, extra) SELECT num, ?2, '' FROM tickets WHERE key = ?1";
const SEED_FLOW: &str = "INSERT INTO flows (key, repo, flow, status, is_active, updated_at, state) VALUES (?1, 'r', 'f', 'running', 1, 't', '{}')";
const SEED_FLOW_COLD: &str =
    "INSERT INTO flow_cold (flow, def, ticket) SELECT num, ?2, 'null' FROM flows WHERE key = ?1";
const SEED_FLOW_JOURNAL: &str =
    "INSERT INTO flow_journal (key, at, line) VALUES (?1, 't', 'started')";
const SEED_RUN: &str = "INSERT INTO runs (run_id, pipeline_id, run_dir, workspace_root, status, started_at, started_at_ms, updated_at_ms, data) VALUES (?1, 'p', '/r', '/w', 'done', 't', 1, 1, '{}')";
const SEED_RUN_STAGE: &str =
    "INSERT INTO run_stages (run_id, position, stage, status) VALUES (?1, 0, 'plan', 'done')";
const TICKET_BODY: &str =
    "SELECT c.body FROM tickets t JOIN ticket_cold c ON c.ticket = t.num WHERE t.key = ?1";
const FLOW_DEF: &str =
    "SELECT c.def FROM flows f JOIN flow_cold c ON c.flow = f.num WHERE f.key = ?1";
const COUNT_STAGES: &str = "SELECT COUNT(*) FROM run_stages WHERE run_id = ?1";
const COUNT_JOURNAL: &str = "SELECT COUNT(*) FROM flow_journal WHERE key = ?1";
const BULK_BYTES: usize = 100_000;

fn run(ws: &TempWorkspace) -> std::process::Output {
    let mut command = common::aidp(ws);
    command
        .args(["state", "vacuum", "--state-dir"])
        .arg(ws.child("state"));
    command.output().expect("state vacuum runs")
}

#[test]
fn it_compacts_the_file_and_keeps_every_cold_row_linked() {
    let ws = TempWorkspace::new("state-vacuum-cli");
    let database = aidp_state::db::StateDb::open_in(&ws.child("state")).unwrap();
    database
        .write(|transaction| {
            let bulk = "x".repeat(BULK_BYTES);
            for key in ["a", "b", "c", "d"] {
                transaction.execute(SEED_TICKET, [key])?;
                transaction.execute(SEED_TICKET_COLD, [key, &bulk])?;
                transaction.execute(SEED_FLOW, [key])?;
                transaction.execute(SEED_FLOW_COLD, [key, &bulk])?;
                transaction.execute(SEED_FLOW_JOURNAL, [key])?;
                transaction.execute(SEED_RUN, [key])?;
                transaction.execute(SEED_RUN_STAGE, [key])?;
            }
            transaction.execute("DELETE FROM tickets WHERE key IN ('a', 'b')", [])?;
            transaction.execute("DELETE FROM flows WHERE key IN ('a', 'b')", [])?;
            Ok(())
        })
        .unwrap();
    database.checkpoint().unwrap();
    drop(database);

    let output = run(&ws);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["bytes_after"].as_u64() < report["bytes_before"].as_u64());

    let database = aidp_state::db::StateDb::open_in(&ws.child("state")).unwrap();
    database
        .read(|connection| {
            for key in ["c", "d"] {
                let body: String = connection.query_row(TICKET_BODY, [key], |row| row.get(0))?;
                assert_eq!(body.len(), BULK_BYTES);
                let def: String = connection.query_row(FLOW_DEF, [key], |row| row.get(0))?;
                assert_eq!(def.len(), BULK_BYTES);
                let journal: i64 = connection.query_row(COUNT_JOURNAL, [key], |row| row.get(0))?;
                let stages: i64 = connection.query_row(COUNT_STAGES, [key], |row| row.get(0))?;
                assert_eq!((journal, stages), (1, 1));
            }
            let cold: i64 =
                connection.query_row("SELECT COUNT(*) FROM ticket_cold", [], |row| row.get(0))?;
            assert_eq!(cold, 2);
            Ok(())
        })
        .unwrap();
}

#[test]
fn it_refuses_while_a_daemon_holds_the_state_directory() {
    let ws = TempWorkspace::new("state-vacuum-locked");
    drop(aidp_state::db::StateDb::open_in(&ws.child("state")).unwrap());
    let _daemon = aidp_gateway::daemon_lock::DaemonLock::acquire(&ws.child("state")).unwrap();
    let output = run(&ws);
    assert!(!output.status.success());
}

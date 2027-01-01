use super::*;
use crate::models::constants::run_sql::{TRANSITION_KIND_RUN, TRANSITION_KIND_STAGE};
use crate::models::run_journal_entry::RunJournalEntry;
use crate::models::run_record::NativeColumns;
use crate::{
    models::run_state::{RunState, StageState, StageStatus},
    run::{find, list_summaries, save_in, update_native_journaled},
};
use std::path::PathBuf;

const OLD: &str = "20250101-000000-aaaa";
const OLDER: &str = "20240101-000000-bbbb";
const FRESH: &str = "20260101-000000-cccc";
const OPEN: &str = "20250102-000000-dddd";
const CORE_ONLY: &str = "20250103-000000-eeee";
const CUTOFF_MS: i64 = 1_700_000_000_000;
const AGE_MS: i64 = 1_000_000;

fn run(run_id: &str) -> RunState {
    let mut run = RunState {
        run_id: run_id.into(),
        pipeline_id: "dev".into(),
        workspace_root: PathBuf::from("/nonexistent/ws"),
        run_dir: PathBuf::from("/nonexistent/run").join(run_id),
        started_at: "2025-01-01T00:00:00+00:00".into(),
        repo: Some("repo".into()),
        stages: vec![StageState {
            name: "plan".into(),
            status: StageStatus::Success,
            summary: Some("long summary".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    run.stage_knowledge
        .insert("plan".into(), "knowledge block".into());
    run.inputs.insert("prompt".into(), serde_json::json!("hi"));
    run
}

fn view(run_id: &str, status: &str) -> NativeColumns {
    NativeColumns {
        status: status.into(),
        is_final: status != "running",
        ended_at: None,
        json: format!(
            "{{\"runId\":\"{run_id}\",\"status\":\"{status}\",\"assumptions\":[{{\"a\":1}}],\"stages\":[{{\"name\":\"plan\",\"signals\":{{\"big\":true}}}}],\"request\":{{\"projectId\":\"p\",\"templateId\":\"dev\",\"ticket\":\"AB-1\",\"target\":\"AB-2\",\"provider\":\"codex\",\"permissionMode\":\"plan\",\"headless\":true,\"model\":\"big\",\"mcpServers\":[{{\"name\":\"x\"}}],\"inputs\":{{\"route\":\"art\",\"feature\":\"F-1\",\"prompt\":\"long text\"}}}}}}"
        ),
    }
}

fn seed(database: &StateDb, run_id: &str, status: &str, ended_at_ms: Option<i64>) {
    save_in(database, &run(run_id), Some(&view(run_id, status))).unwrap();
    database
        .write(|transaction| {
            transaction.execute(
                "UPDATE runs SET ended_at_ms = ?2 WHERE run_id = ?1",
                params![run_id, ended_at_ms],
            )?;
            Ok(())
        })
        .unwrap();
}

fn database_with_runs() -> StateDb {
    let database = StateDb::open_in_memory().unwrap();
    seed(&database, OLD, "done", Some(CUTOFF_MS - AGE_MS));
    seed(&database, OLDER, "cancelled", Some(CUTOFF_MS - 2 * AGE_MS));
    seed(&database, FRESH, "done", Some(CUTOFF_MS + AGE_MS));
    seed(&database, OPEN, "running", None);
    save_in(&database, &run(CORE_ONLY), None).unwrap();
    database
        .write(|transaction| {
            transaction.execute(
                "UPDATE runs SET is_final = 1, ended_at_ms = ?1 WHERE run_id = ?2",
                params![CUTOFF_MS - AGE_MS, CORE_ONLY],
            )?;
            Ok(())
        })
        .unwrap();
    database
}

fn purged_ids(database: &StateDb) -> Vec<String> {
    database
        .read(|connection| {
            let mut select = connection
                .prepare("SELECT run_id FROM runs WHERE detail_purged = 1 ORDER BY run_id")?;
            let rows = select.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap()
}

#[test]
fn only_old_final_daemon_runs_are_purged_oldest_first_and_within_the_batch() {
    let database = database_with_runs();
    let first = purge_details(&database, CUTOFF_MS, 1).unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].run_id, OLDER);
    assert_eq!(
        PathBuf::from(&first[0].run_dir),
        PathBuf::from("/nonexistent/run").join(OLDER)
    );
    let second = purge_details(&database, CUTOFF_MS, 10).unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].run_id, OLD);
    assert!(purge_details(&database, CUTOFF_MS, 10).unwrap().is_empty());
    assert_eq!(purged_ids(&database), [OLDER, OLD]);
}

#[test]
fn rows_without_a_usable_end_instant_are_never_selected() {
    let database = StateDb::open_in_memory().unwrap();
    seed(&database, OLD, "done", None);
    seed(&database, OLDER, "done", Some(0));
    seed(&database, FRESH, "done", Some(-5));
    assert!(purge_details(&database, CUTOFF_MS, 10).unwrap().is_empty());
}

#[test]
fn a_purged_run_keeps_its_summary_stage_rows_and_costs_and_loses_its_detail() {
    let database = StateDb::open_in_memory().unwrap();
    let mut with_cost = run(OLD);
    with_cost.cost = Some(crate::models::run_state::RunCost {
        total_usd: Some(1.5),
        tokens_billable: 42,
        pricing_version: None,
        captured_at: "t".into(),
        by_model: Default::default(),
    });
    save_in(&database, &with_cost, Some(&view(OLD, "running"))).unwrap();
    update_native_journaled(&database, OLD, |_, _, journal| {
        journal.push(RunJournalEntry {
            stage_row: None,
            event: 1,
            to_state: 5,
        });
        journal.push(RunJournalEntry {
            stage_row: Some(0),
            event: 1,
            to_state: 5,
        });
        Ok((view(OLD, "done"), ()))
    })
    .unwrap();
    database
        .write(|transaction| {
            transaction.execute("UPDATE runs SET ended_at_ms = ?1", [CUTOFF_MS - AGE_MS])?;
            Ok(())
        })
        .unwrap();
    let before = list_summaries(&database, &Default::default()).unwrap();

    purge_details(&database, CUTOFF_MS, 10).unwrap();

    let after = list_summaries(&database, &Default::default()).unwrap();
    assert_eq!(after.len(), 1);
    assert!(after[0].detail_purged);
    assert_eq!(
        (
            after[0].status.as_str(),
            after[0].cost_usd,
            after[0].tokens_billable
        ),
        (before[0].status.as_str(), Some(1.5), Some(42))
    );
    let record = find(&database, OLD).unwrap().unwrap();
    assert!(record.detail_purged);
    assert!(record.state.stage_knowledge.is_empty());
    assert!(record.state.inputs.is_empty());
    assert_eq!(record.state.stages[0].summary, None);
    assert_eq!(record.state.stages[0].status, StageStatus::Success);
    assert_eq!(record.state.cost.unwrap().tokens_billable, 42);
    let view: serde_json::Value = serde_json::from_str(record.native.as_deref().unwrap()).unwrap();
    assert_eq!(view["detailPurged"], true);
    assert_eq!(view["status"], "done");
    assert!(view.get("assumptions").is_none());
    assert_eq!(view["stages"][0]["signals"]["big"], true);
    assert_eq!(
        view["request"],
        serde_json::json!({"projectId":"p","templateId":"dev","ticket":"AB-1","target":"AB-2","provider":"codex","permissionMode":"plan","headless":true,"inputs":{"route":"art","feature":"F-1"}})
    );
    let counts: (i64, i64, i64) = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT (SELECT COUNT(*) FROM run_cold), (SELECT COUNT(*) FROM run_stages), (SELECT COUNT(*) FROM transitions WHERE kind IN (?1, ?2))",
                [TRANSITION_KIND_RUN, TRANSITION_KIND_STAGE],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?)
        })
        .unwrap();
    assert_eq!(counts, (1, 1, 0));
}

#[test]
fn a_row_whose_documents_are_not_json_is_marked_and_not_selected_again() {
    let database = database_with_runs();
    database
        .write(|transaction| {
            transaction.execute(
                "UPDATE runs SET data = 'not json', native = 'nor this' WHERE run_id = ?1",
                [OLD],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(purge_details(&database, CUTOFF_MS, 10).unwrap().len(), 2);
    assert!(purge_details(&database, CUTOFF_MS, 10).unwrap().is_empty());
}

#[test]
fn a_write_never_brings_the_cold_row_of_a_purged_run_back() {
    let database = database_with_runs();
    purge_details(&database, CUTOFF_MS, 10).unwrap();
    crate::run::update(&database, OLD, |fresh| {
        fresh.pending_gate = Some("late".into());
        Ok(())
    })
    .unwrap();
    let cold: i64 = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT COUNT(*) FROM run_cold c JOIN runs r ON r.num = c.run WHERE r.run_id = ?1",
                [OLD],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(cold, 1);
}

#[test]
fn purging_bumps_the_revision_and_the_update_instant() {
    let database = database_with_runs();
    let read = || -> (i64, i64) {
        database
            .read(|connection| {
                Ok(connection.query_row(
                    "SELECT revision, updated_at_ms FROM runs WHERE run_id = ?1",
                    [OLD],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?)
            })
            .unwrap()
    };
    let before = read();
    purge_details(&database, CUTOFF_MS, 10).unwrap();
    let after = read();
    assert_eq!(after.0, before.0 + 1);
    assert!(after.1 > before.1);
}

#[test]
fn the_purge_query_is_served_by_the_partial_index() {
    let database = StateDb::open_in_memory().unwrap();
    let plan: String = database
        .read(|connection| {
            let mut statement =
                connection.prepare(&format!("EXPLAIN QUERY PLAN {SELECT_PURGEABLE_RUNS}"))?;
            let rows =
                statement.query_map(params![CUTOFF_MS, 10], |row| row.get::<_, String>(3))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.join(" | "))
        })
        .unwrap();
    assert!(plan.contains("USING INDEX runs_purgeable"), "{plan}");
    assert!(!plan.contains("USE TEMP B-TREE"), "{plan}");
}

const LEGACY_DATES: [(&str, i64); 5] = [
    ("old-1", CUTOFF_MS - 2 * AGE_MS),
    ("old-2", CUTOFF_MS - AGE_MS),
    ("fresh", CUTOFF_MS + AGE_MS),
    ("undated", 0),
    ("negative", -5),
];

fn database_with_legacy_documents() -> StateDb {
    let database = StateDb::open_in_memory().unwrap();
    database
        .write(|transaction| {
            for (key, imported_at_ms) in LEGACY_DATES {
                transaction.execute(
                    "INSERT INTO legacy_documents (kind, key, name, text, imported_at_ms) VALUES ('run', ?1, 'run-state.json', '{}', ?2)",
                    params![key, imported_at_ms],
                )?;
            }
            Ok(())
        })
        .unwrap();
    database
}

fn legacy_keys(database: &StateDb) -> Vec<String> {
    database
        .read(|connection| {
            let mut select = connection.prepare("SELECT key FROM legacy_documents ORDER BY key")?;
            let rows = select.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
        .unwrap()
}

#[test]
fn only_dated_legacy_documents_older_than_the_cutoff_go_oldest_first_within_the_batch() {
    let database = database_with_legacy_documents();
    assert_eq!(purge_legacy_documents(&database, CUTOFF_MS, 1).unwrap(), 1);
    assert_eq!(
        legacy_keys(&database),
        ["fresh", "negative", "old-2", "undated"]
    );
    assert_eq!(purge_legacy_documents(&database, CUTOFF_MS, 10).unwrap(), 1);
    assert_eq!(purge_legacy_documents(&database, CUTOFF_MS, 10).unwrap(), 0);
    assert_eq!(legacy_keys(&database), ["fresh", "negative", "undated"]);
}

#[test]
fn the_legacy_purge_is_served_by_the_partial_index() {
    let database = StateDb::open_in_memory().unwrap();
    let plan: String = database
        .read(|connection| {
            let mut statement =
                connection.prepare(&format!("EXPLAIN QUERY PLAN {DELETE_OLD_LEGACY_DOCUMENTS}"))?;
            let rows =
                statement.query_map(params![CUTOFF_MS, 10], |row| row.get::<_, String>(3))?;
            Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?.join(" | "))
        })
        .unwrap();
    assert!(
        plan.contains("USING INDEX legacy_documents_purgeable"),
        "{plan}"
    );
    assert!(!plan.contains("SCAN legacy_documents"), "{plan}");
}

#[test]
fn the_purge_query_lists_every_final_run_status() {
    let listed: Vec<String> = crate::models::enums::run_status::RunStatus::ALL
        .into_iter()
        .filter(|status| status.is_terminal())
        .map(|status| format!("'{}'", status.as_str()))
        .collect();
    let clause = format!("status IN ({})", listed.join(", "));
    assert!(SELECT_PURGEABLE_RUNS.contains(&clause), "{clause}");
}

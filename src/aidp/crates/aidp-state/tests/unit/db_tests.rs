use super::*;
use crate::models::constants::schema::{MIGRATIONS, PRAGMA_USER_VERSION};
use std::sync::Arc;

const TABLE: &str = "CREATE TABLE IF NOT EXISTS rows (id INTEGER PRIMARY KEY, value TEXT NOT NULL)";
const INSERT: &str = "INSERT INTO rows (value) VALUES (?1)";
const COUNT: &str = "SELECT COUNT(*) FROM rows";
const META_KEY: &str = "k";
const META_VALUE: &str = "v";
const THREADS: usize = 8;
const ROWS_PER_THREAD: usize = 50;
const FAILURE: &str = "boom";

fn pragma_i64(db: &StateDb, name: &str) -> i64 {
    db.read(|c| Ok(c.pragma_query_value(None, name, |r| r.get(0))?))
        .unwrap()
}

fn count(db: &StateDb) -> i64 {
    db.read(|c| Ok(c.query_row(COUNT, [], |r| r.get(0))?))
        .unwrap()
}

#[test]
fn migrations_apply_once_and_are_idempotent_on_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open_in(dir.path()).unwrap();
    assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len());
    db.write(|tx| {
        tx.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)",
            [META_KEY, META_VALUE],
        )?;
        Ok(())
    })
    .unwrap();
    drop(db);
    let again = StateDb::open_in(dir.path()).unwrap();
    assert_eq!(again.schema_version().unwrap(), MIGRATIONS.len());
    let value: String = again
        .read(|c| {
            Ok(
                c.query_row("SELECT value FROM meta WHERE key = ?1", [META_KEY], |r| {
                    r.get(0)
                })?,
            )
        })
        .unwrap();
    assert_eq!(value, META_VALUE);
}

#[test]
fn newer_database_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = db_path(dir.path());
    drop(StateDb::open(&path).unwrap());
    let raw = Connection::open(&path).unwrap();
    raw.pragma_update(None, PRAGMA_USER_VERSION, MIGRATIONS.len() + 1)
        .unwrap();
    drop(raw);
    let error = StateDb::open(&path).err().unwrap().to_string();
    assert!(error.contains("upgrade aidp"), "{error}");
}

#[test]
fn pragmas_are_applied() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::open_in(dir.path()).unwrap();
    let mode: String = db
        .read(|c| Ok(c.pragma_query_value(None, PRAGMA_JOURNAL_MODE, |r| r.get(0))?))
        .unwrap();
    assert_eq!(mode.to_uppercase(), JOURNAL_MODE_WAL);
    assert_eq!(pragma_i64(&db, PRAGMA_FOREIGN_KEYS), 1);
    assert_eq!(pragma_i64(&db, PRAGMA_CACHE_SIZE), CACHE_SIZE_KIB_NEGATIVE);
    assert_eq!(pragma_i64(&db, PRAGMA_MMAP_SIZE), MMAP_SIZE_BYTES);
    assert_eq!(
        pragma_i64(&db, PRAGMA_JOURNAL_SIZE_LIMIT),
        JOURNAL_SIZE_LIMIT_BYTES
    );
    assert_eq!(pragma_i64(&db, PRAGMA_SYNCHRONOUS), 1);
}

#[test]
fn in_memory_database_is_migrated() {
    let db = StateDb::open_in_memory().unwrap();
    assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len());
    assert!(db.file_path().is_none());
}

#[test]
fn shared_returns_the_same_handle_then_a_new_one_after_drop() {
    let dir = tempfile::tempdir().unwrap();
    let path = db_path(dir.path());
    let first = StateDb::shared(&path).unwrap();
    let second = StateDb::shared(&path).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    let alias = dir.path().join(".").join("state.db");
    assert!(Arc::ptr_eq(&first, &StateDb::shared(&alias).unwrap()));
    let weak = Arc::downgrade(&first);
    drop((first, second));
    assert!(weak.upgrade().is_none());
    let third = StateDb::shared(&path).unwrap();
    assert_eq!(Arc::strong_count(&third), 1);
}

#[test]
fn failing_write_rolls_back() {
    let db = StateDb::open_in_memory().unwrap();
    db.write(|tx| Ok(tx.execute_batch(TABLE)?)).unwrap();
    let result: anyhow::Result<()> = db.write(|tx| {
        tx.execute(INSERT, ["kept?"])?;
        anyhow::bail!(FAILURE)
    });
    assert_eq!(result.unwrap_err().to_string(), FAILURE);
    assert_eq!(count(&db), 0);
    db.write(|tx| Ok(tx.execute(INSERT, ["kept"])?)).unwrap();
    assert_eq!(count(&db), 1);
}

#[test]
fn concurrent_threads_write_through_one_handle() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::shared(&db_path(dir.path())).unwrap();
    db.write(|tx| Ok(tx.execute_batch(TABLE)?)).unwrap();
    let workers: Vec<_> = (0..THREADS)
        .map(|thread| {
            let db = Arc::clone(&db);
            std::thread::spawn(move || {
                for row in 0..ROWS_PER_THREAD {
                    db.write(|tx| Ok(tx.execute(INSERT, [format!("{thread}-{row}")])?))
                        .unwrap();
                }
            })
        })
        .collect();
    for worker in workers {
        worker.join().unwrap();
    }
    assert_eq!(count(&db), (THREADS * ROWS_PER_THREAD) as i64);
}

#[test]
fn recorded_statements_are_those_the_current_thread_ran() {
    let database = StateDb::open_in_memory().unwrap();
    crate::statement_trace::start();
    database
        .read(|connection| {
            Ok(
                connection
                    .query_row("SELECT COUNT(*) FROM meta", [], |row| row.get::<_, i64>(0))?,
            )
        })
        .unwrap();
    let other = std::thread::spawn(|| {
        let elsewhere = StateDb::open_in_memory().unwrap();
        elsewhere
            .read(|connection| Ok(connection.execute_batch("SELECT 1")?))
            .unwrap();
    });
    other.join().unwrap();
    let statements = crate::statement_trace::finish();
    assert_eq!(statements, ["SELECT COUNT(*) FROM meta"]);
    assert!(crate::statement_trace::finish().is_empty());
}

#[test]
fn a_checkpoint_empties_the_write_ahead_log_of_a_file_database() {
    let directory = tempfile::tempdir().unwrap();
    let database = StateDb::open_in(directory.path()).unwrap();
    database
        .write(|transaction| {
            transaction.execute("INSERT INTO meta (key, value) VALUES ('probe', 'x')", [])?;
            Ok(())
        })
        .unwrap();
    let wal = directory.path().join("state.db-wal");
    assert!(std::fs::metadata(&wal).unwrap().len() > 0);
    assert!(database.has_written());
    database.checkpoint().unwrap();
    assert_eq!(std::fs::metadata(&wal).unwrap().len(), 0);
    StateDb::open_in_memory().unwrap().checkpoint().unwrap();
}

const COLD_MIGRATION_INDEX: usize = 11;
const SEED_SESSION: &str = "INSERT INTO sessions (id, project_id, project_name, status, started_at, origin_kind, workspace_key, data) VALUES (?1, 'p', 'p', 'done', 't', 'ui', 'w', ?2)";
const SELECT_COLD: &str = "SELECT c.prompt, c.inputs, s.data FROM sessions s JOIN session_cold c ON c.session = s.rowid WHERE s.id = ?1";
const FULL_DATA: &str = r#"{"id":"a","prompt":"do it","inputs":{"k":"v"},"turns":2}"#;
const BARE_DATA: &str = r#"{"id":"b","turns":0}"#;

#[test]
fn cold_migration_moves_prompt_and_inputs_out_of_sessions_data() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..COLD_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, COLD_MIGRATION_INDEX)
        .unwrap();
    connection.execute(SEED_SESSION, ["a", FULL_DATA]).unwrap();
    connection.execute(SEED_SESSION, ["b", BARE_DATA]).unwrap();
    migrate(&mut connection).unwrap();
    let read = |id: &str| -> (String, String, String) {
        connection
            .query_row(SELECT_COLD, [id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .unwrap()
    };
    let (prompt, inputs, data) = read("a");
    assert_eq!(
        (prompt.as_str(), inputs.as_str()),
        ("do it", r#"{"k":"v"}"#)
    );
    assert_eq!(data, r#"{"id":"a","turns":2}"#);
    let (prompt, inputs, data) = read("b");
    assert_eq!((prompt.as_str(), inputs.as_str()), ("", "null"));
    assert_eq!(data, BARE_DATA);
}

const NUM_MIGRATION_INDEX: usize = 10;
const SESSION_INDEXES: [&str; 7] = [
    "sessions_activity",
    "sessions_recent",
    "sessions_status",
    "sessions_project",
    "sessions_ticket",
    "sessions_open",
    "sessions_workspace",
];
const INDEX_EXISTS: &str = "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1";
const SELECT_NUM: &str = "SELECT num FROM sessions WHERE id = ?1";
const SEED_TRANSITION: &str =
    "INSERT INTO transitions (kind, entity, seq, event, to_state, at_ms) VALUES (1, ?1, 1, 0, 0, 0)";
const SEED_COLD: &str =
    "INSERT INTO session_cold (session, prompt, inputs) VALUES (?1, ?2, 'null')";
const OWN_ROWS: &str = "SELECT (SELECT COUNT(*) FROM transitions WHERE entity = s.num), (SELECT prompt FROM session_cold WHERE session = s.num) FROM sessions s WHERE s.id = ?1";

#[test]
fn old_sessions_table_is_rebuilt_with_a_stable_key_and_its_indexes() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..NUM_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, NUM_MIGRATION_INDEX)
        .unwrap();
    connection.execute(SEED_SESSION, ["a", BARE_DATA]).unwrap();
    connection.execute(SEED_SESSION, ["b", BARE_DATA]).unwrap();
    migrate(&mut connection).unwrap();
    for id in ["a", "b"] {
        connection
            .query_row(SELECT_NUM, [id], |row| row.get::<_, i64>(0))
            .unwrap();
    }
    for index in SESSION_INDEXES {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
}

#[test]
fn vacuum_keeps_journal_and_cold_rows_with_their_session() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    let ids = ["a", "b", "c", "d"];
    for id in ids {
        connection.execute(SEED_SESSION, [id, BARE_DATA]).unwrap();
        let num: i64 = connection
            .query_row(SELECT_NUM, [id], |row| row.get(0))
            .unwrap();
        connection.execute(SEED_TRANSITION, [num]).unwrap();
        connection
            .execute(SEED_COLD, rusqlite::params![num, id])
            .unwrap();
    }
    connection
        .execute("DELETE FROM sessions WHERE id IN ('a', 'b')", [])
        .unwrap();
    connection.execute_batch("VACUUM").unwrap();
    for id in ["c", "d"] {
        let (journal, prompt): (i64, String) = connection
            .query_row(OWN_ROWS, [id], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap();
        assert_eq!((journal, prompt.as_str()), (1, id));
    }
}

const RUN_KEYS_MIGRATION_INDEX: usize = 13;
const RUN_INDEXES: [&str; 7] = [
    "runs_feature",
    "runs_repo",
    "runs_open",
    "runs_recent",
    "runs_workflow",
    "runs_dir",
    "runs_unsettled",
];
const SEED_RUN: &str = "INSERT INTO runs (run_id, pipeline_id, run_dir, workspace_root, status, started_at, started_at_ms, updated_at_ms, data, native) VALUES (?1, 'p', '/r', '/w', 'running', 't', 1, 1, '{}', '{}')";
const SEED_RUN_STAGE: &str =
    "INSERT INTO run_stages (run_id, position, stage, status) VALUES (?1, ?2, ?3, 'done')";
const SELECT_RUN_NUM: &str = "SELECT num FROM runs WHERE run_id = ?1";
const SEED_RUN_TRANSITION: &str =
    "INSERT INTO transitions (kind, entity, seq, event, to_state, at_ms) VALUES (?1, ?2, 1, 0, 0, 0)";
const STAGE_STRIDE: i64 = 1_048_576;
const COUNT_TRANSITIONS: &str = "SELECT COUNT(*) FROM transitions";
const COUNT_RUN_STAGES: &str = "SELECT COUNT(*) FROM run_stages WHERE run_id = ?1";

#[test]
fn old_runs_table_is_rebuilt_keeping_rows_ids_stages_and_indexes() {
    let mut connection = Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    for script in &MIGRATIONS[..RUN_KEYS_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, RUN_KEYS_MIGRATION_INDEX)
        .unwrap();
    let before: Vec<(String, i64)> = ["a", "b"]
        .into_iter()
        .map(|id| {
            connection.execute(SEED_RUN, [id]).unwrap();
            connection
                .execute(SEED_RUN_STAGE, rusqlite::params![id, 0, "plan"])
                .unwrap();
            connection
                .execute(SEED_RUN_STAGE, rusqlite::params![id, 1, "build"])
                .unwrap();
            let rowid = connection
                .query_row("SELECT rowid FROM runs WHERE run_id = ?1", [id], |row| {
                    row.get(0)
                })
                .unwrap();
            (id.to_string(), rowid)
        })
        .collect();
    migrate(&mut connection).unwrap();
    for (id, rowid) in before {
        let num: i64 = connection
            .query_row(SELECT_RUN_NUM, [&id], |row| row.get(0))
            .unwrap();
        assert_eq!(num, rowid);
        let stages: i64 = connection
            .query_row(COUNT_RUN_STAGES, [&id], |row| row.get(0))
            .unwrap();
        assert_eq!(stages, 2);
    }
    for index in RUN_INDEXES {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
    let native: String = connection
        .query_row("SELECT native FROM runs WHERE run_id = 'a'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(native, "{}");
    connection
        .execute("DELETE FROM runs WHERE run_id = 'a'", [])
        .unwrap();
    let orphans: i64 = connection
        .query_row(COUNT_RUN_STAGES, ["a"], |row| row.get(0))
        .unwrap();
    assert_eq!(orphans, 0);
}

#[test]
fn deleting_a_run_deletes_its_journal_and_vacuum_keeps_the_others() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    let mut nums = Vec::new();
    for id in ["a", "b", "c"] {
        connection.execute(SEED_RUN, [id]).unwrap();
        let num: i64 = connection
            .query_row(SELECT_RUN_NUM, [id], |row| row.get(0))
            .unwrap();
        connection.execute(SEED_RUN_TRANSITION, [2, num]).unwrap();
        connection
            .execute(SEED_RUN_TRANSITION, [3, num * STAGE_STRIDE + 7])
            .unwrap();
        nums.push(num);
    }
    connection
        .execute("DELETE FROM runs WHERE run_id = 'a'", [])
        .unwrap();
    connection.execute_batch("VACUUM").unwrap();
    let left: i64 = connection
        .query_row(COUNT_TRANSITIONS, [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 4);
    for num in &nums[1..] {
        let kept: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM transitions WHERE kind IN (2, 3) AND entity IN (?1, ?2)",
                rusqlite::params![num, num * STAGE_STRIDE + 7],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, 2);
    }
}

const FLOW_COLD_MIGRATION_INDEX: usize = 14;
const FLOW_INDEXES: [&str; 3] = ["flows_active", "flows_repo", "flows_purgeable"];
const SEED_FLOW: &str = "INSERT INTO flows (key, repo, flow, status, is_active, updated_at, state) VALUES (?1, 'r', 'f', 'running', 1, 't', ?2)";
const SEED_FLOW_RUNTIME_ONLY: &str =
    "INSERT INTO flows (key, repo, runtime) VALUES (?1, 'r', '{\"x\":1}')";
const SEED_FLOW_JOURNAL: &str =
    "INSERT INTO flow_journal (key, at, line) VALUES (?1, 't', 'started')";
const SELECT_FLOW_COLD: &str = "SELECT f.num, f.state, c.def, c.ticket FROM flows f LEFT JOIN flow_cold c ON c.flow = f.num WHERE f.key = ?1";
const OLD_FLOW_STATE: &str = r#"{"key":"A-1","def":{"id":"f","version":2,"steps":[]},"status":"running","ticket":{"key":"A-1","service":"s"},"seq":3}"#;
const NULL_TICKET_FLOW_STATE: &str =
    r#"{"key":"B-1","def":{"id":"f","version":1},"status":"done"}"#;

#[test]
fn old_flows_table_is_rebuilt_moving_the_definition_and_ticket_to_the_cold_table() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..FLOW_COLD_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, FLOW_COLD_MIGRATION_INDEX)
        .unwrap();
    connection
        .execute(SEED_FLOW, ["A-1", OLD_FLOW_STATE])
        .unwrap();
    connection
        .execute(SEED_FLOW, ["B-1", NULL_TICKET_FLOW_STATE])
        .unwrap();
    connection.execute(SEED_FLOW_RUNTIME_ONLY, ["C-1"]).unwrap();
    connection.execute(SEED_FLOW_JOURNAL, ["A-1"]).unwrap();
    migrate(&mut connection).unwrap();
    let read = |key: &str| -> (i64, Option<String>, Option<String>, Option<String>) {
        connection
            .query_row(SELECT_FLOW_COLD, [key], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
    };
    let (_, hot, def, ticket) = read("A-1");
    assert_eq!(
        hot.as_deref(),
        Some(r#"{"key":"A-1","status":"running","seq":3}"#)
    );
    assert_eq!(def.as_deref(), Some(r#"{"id":"f","version":2,"steps":[]}"#));
    assert_eq!(ticket.as_deref(), Some(r#"{"key":"A-1","service":"s"}"#));
    let (_, hot, def, ticket) = read("B-1");
    assert_eq!(hot.as_deref(), Some(r#"{"key":"B-1","status":"done"}"#));
    assert_eq!(def.as_deref(), Some(r#"{"id":"f","version":1}"#));
    assert_eq!(ticket.as_deref(), Some("null"));
    let (_, hot, def, ticket) = read("C-1");
    assert_eq!((hot, def, ticket), (None, None, None));
    let journal: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM flow_journal WHERE key = 'A-1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(journal, 1);
    for index in FLOW_INDEXES {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
}

#[test]
fn vacuum_keeps_the_cold_rows_of_flows_with_their_flow() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    for key in ["a", "b", "c", "d"] {
        connection.execute(SEED_FLOW, [key, "{}"]).unwrap();
        connection
            .execute(
                "INSERT INTO flow_cold (flow, def, ticket) SELECT num, ?2, 'null' FROM flows WHERE key = ?1",
                [key, key],
            )
            .unwrap();
    }
    connection
        .execute("DELETE FROM flows WHERE key IN ('a', 'b')", [])
        .unwrap();
    connection.execute_batch("VACUUM").unwrap();
    for key in ["c", "d"] {
        let (_, _, def, _) = connection
            .query_row(SELECT_FLOW_COLD, [key], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .unwrap();
        assert_eq!(def.as_deref(), Some(key));
    }
}

const TICKET_COLD_MIGRATION_INDEX: usize = 15;
const TICKET_INDEXES: [&str; 8] = [
    "tickets_status_archived",
    "tickets_service_archived",
    "tickets_source_archived",
    "tickets_github",
    "tickets_key_number",
    "tickets_run",
    "tickets_session",
    "tickets_source_updated",
];
const TICKET_TRIGGERS: [&str; 4] = [
    "tickets_text_inserted",
    "tickets_text_changed",
    "ticket_cold_text_changed",
    "tickets_cold_cleanup",
];
const TRIGGER_EXISTS: &str =
    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND name = ?1";
const SEED_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, summary, body, extra, data, created_at_ms, updated_at_ms) VALUES (?1, 's', 'todo', 'local', 'Task', 2, 'sum', ?2, ?3, ?4, 1, 1)";
const SEED_NEW_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, summary, data, created_at_ms, updated_at_ms) VALUES (?1, 's', 'todo', 'local', 'Task', 2, 'sum', '{}', 1, 1)";
const SELECT_TICKET_COLD: &str = "SELECT t.num, t.revision, t.data, c.body, c.extra FROM tickets t JOIN ticket_cold c ON c.ticket = t.num WHERE t.key = ?1";
const DIRTY_KEYS: &str = "SELECT key FROM ticket_text_dirty ORDER BY key";

fn dirty_keys(connection: &Connection) -> Vec<String> {
    let mut statement = connection.prepare(DIRTY_KEYS).unwrap();
    let rows = statement.query_map([], |row| row.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn old_tickets_table_is_rebuilt_moving_body_and_extra_to_the_cold_table() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..TICKET_COLD_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, TICKET_COLD_MIGRATION_INDEX)
        .unwrap();
    connection
        .execute(SEED_TICKET, ["A-1", "body a", "k: v\n", r#"{"key":"A-1"}"#])
        .unwrap();
    connection
        .execute(SEED_TICKET, ["B-2", "", "", "not json"])
        .unwrap();
    connection
        .execute("UPDATE tickets SET revision = 4 WHERE key = 'A-1'", [])
        .unwrap();
    connection
        .execute(
            "INSERT INTO ticket_events (at_ms, ticket_key, to_status, actor) VALUES (1, 'A-1', 'todo', 'cli')",
            [],
        )
        .unwrap();
    let rowids: Vec<i64> = ["A-1", "B-2"]
        .iter()
        .map(|key| {
            connection
                .query_row("SELECT rowid FROM tickets WHERE key = ?1", [key], |row| {
                    row.get(0)
                })
                .unwrap()
        })
        .collect();
    migrate(&mut connection).unwrap();
    let read = |key: &str| -> (i64, i64, String, String, String) {
        connection
            .query_row(SELECT_TICKET_COLD, [key], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .unwrap()
    };
    let (num, revision, data, body, extra) = read("A-1");
    assert_eq!((num, revision), (rowids[0], 4));
    assert_eq!(
        (data.as_str(), body.as_str(), extra.as_str()),
        (r#"{"key":"A-1"}"#, "body a", "k: v\n")
    );
    let (num, _, data, body, extra) = read("B-2");
    assert_eq!(num, rowids[1]);
    assert_eq!(
        (data.as_str(), body.as_str(), extra.as_str()),
        ("not json", "", "")
    );
    for index in TICKET_INDEXES {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
    for trigger in TICKET_TRIGGERS {
        let found: i64 = connection
            .query_row(TRIGGER_EXISTS, [trigger], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{trigger}");
    }
    let events: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM ticket_events WHERE ticket_key = 'A-1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(events, 1);
}

#[test]
fn ticket_cold_triggers_queue_only_changed_text_and_vacuum_keeps_cold_rows() {
    let mut connection = Connection::open_in_memory().unwrap();
    migrate(&mut connection).unwrap();
    for key in ["a", "b", "c", "d"] {
        connection.execute(SEED_NEW_TICKET, [key]).unwrap();
        connection
            .execute(
                "INSERT INTO ticket_cold (ticket, body, extra) SELECT num, ?2, '' FROM tickets WHERE key = ?1",
                [key, key],
            )
            .unwrap();
    }
    connection
        .execute("DELETE FROM ticket_text_dirty", [])
        .unwrap();
    connection
        .execute("UPDATE ticket_cold SET extra = 'x'", [])
        .unwrap();
    assert!(dirty_keys(&connection).is_empty());
    connection
        .execute(
            "UPDATE ticket_cold SET body = 'new' WHERE ticket = (SELECT num FROM tickets WHERE key = 'c')",
            [],
        )
        .unwrap();
    assert_eq!(dirty_keys(&connection), ["c"]);
    connection
        .execute("DELETE FROM tickets WHERE key IN ('a', 'b')", [])
        .unwrap();
    let cold: i64 = connection
        .query_row("SELECT COUNT(*) FROM ticket_cold", [], |row| row.get(0))
        .unwrap();
    assert_eq!(cold, 2);
    connection.execute_batch("VACUUM").unwrap();
    for (key, body) in [("c", "new"), ("d", "d")] {
        let (_, _, _, found, _) = connection
            .query_row(SELECT_TICKET_COLD, [key], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .unwrap();
        assert_eq!(found, body);
    }
}

const RUN_COLD_MIGRATION_INDEX: usize = 18;
const RUN_TRIGGERS: [&str; 2] = ["runs_journal_cleanup", "runs_cold_cleanup"];
const SEED_RUN_BODY: &str = "INSERT INTO runs (run_id, pipeline_id, run_dir, workspace_root, status, started_at, started_at_ms, updated_at_ms, data, native) VALUES (?1, 'p', '/r', '/w', 'running', 't', 1, 1, ?2, ?3)";
const SELECT_RUN_COLD: &str = "SELECT r.data, r.native, c.request, c.state FROM runs r LEFT JOIN run_cold c ON c.run = r.num WHERE r.run_id = ?1";
const OLD_RUN_DATA: &str = r#"{"run_id":"a","inputs":{"prompt":"hi"},"plan":[["x"]],"stages":[],"knowledge_snapshot":{"entries":["n"]},"init_warnings":["w"],"cost":null}"#;
const OLD_RUN_NATIVE: &str = r#"{"runId":"a","status":"running","request":{"projectId":"p","templateId":"t"},"plan":[["x"]]}"#;

#[test]
fn old_runs_move_their_launch_data_to_the_cold_table_and_keep_every_index_and_trigger() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..RUN_COLD_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, RUN_COLD_MIGRATION_INDEX)
        .unwrap();
    for (id, data, native) in [
        ("a", OLD_RUN_DATA, Some(OLD_RUN_NATIVE)),
        ("b", "not json", Some("also not json")),
        ("c", "{\"run_id\":\"c\"}", None),
    ] {
        connection
            .execute(SEED_RUN_BODY, rusqlite::params![id, data, native])
            .unwrap();
    }
    migrate(&mut connection).unwrap();
    let read = |id: &str| -> (String, Option<String>, Option<String>, Option<String>) {
        connection
            .query_row(SELECT_RUN_COLD, [id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
    };
    let (data, native, request, state) = read("a");
    assert_eq!(data, r#"{"run_id":"a","stages":[],"cost":null}"#);
    assert_eq!(
        native.as_deref(),
        Some(r#"{"runId":"a","status":"running","plan":[["x"]]}"#)
    );
    assert_eq!(
        request.as_deref(),
        Some(r#"{"projectId":"p","templateId":"t"}"#)
    );
    assert_eq!(
        state.as_deref(),
        Some(
            r#"{"inputs":{"prompt":"hi"},"plan":[["x"]],"knowledge_graph":null,"knowledge_snapshot":{"entries":["n"]},"init_warnings":["w"]}"#
        )
    );
    assert_eq!(
        read("b"),
        ("not json".into(), Some("also not json".into()), None, None)
    );
    let (data, native, request, _) = read("c");
    assert_eq!(
        (data.as_str(), native, request.as_deref()),
        ("{\"run_id\":\"c\"}", None, Some("null"))
    );
    for index in RUN_INDEXES {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
    for trigger in RUN_TRIGGERS {
        let found: i64 = connection
            .query_row(TRIGGER_EXISTS, [trigger], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{trigger}");
    }
    connection
        .execute("DELETE FROM runs WHERE run_id = 'a'", [])
        .unwrap();
    connection.execute_batch("VACUUM").unwrap();
    let cold: i64 = connection
        .query_row("SELECT COUNT(*) FROM run_cold", [], |row| row.get(0))
        .unwrap();
    assert_eq!(cold, 1);
    let (_, _, request, _) = read("c");
    assert_eq!(request.as_deref(), Some("null"));
}

#[test]
fn runs_gain_the_purge_flag_and_its_partial_index_without_losing_a_row() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..RUN_COLD_MIGRATION_INDEX + 1] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, RUN_COLD_MIGRATION_INDEX + 1)
        .unwrap();
    connection.execute(SEED_RUN, ["a"]).unwrap();
    migrate(&mut connection).unwrap();
    let purged: i64 = connection
        .query_row(
            "SELECT detail_purged FROM runs WHERE run_id = 'a'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(purged, 0);
    for index in RUN_INDEXES.iter().chain(&["runs_purgeable"]) {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
    for trigger in RUN_TRIGGERS {
        let found: i64 = connection
            .query_row(TRIGGER_EXISTS, [trigger], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{trigger}");
    }
    connection.execute_batch("VACUUM").unwrap();
    let rows: i64 = connection
        .query_row("SELECT COUNT(*) FROM runs", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1);
}

const LEGACY_PURGE_MIGRATION_INDEX: usize = 20;
const TICKET_PURGE_MIGRATION_INDEX: usize = 21;
const SEED_ARCHIVABLE_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, archived, summary, data, created_at_ms, updated_at_ms) VALUES (?1, 's', 'done', 'local', 'Task', 2, ?2, 'sum', ?3, 1, 1)";
const SELECT_ARCHIVE_COLUMNS: &str =
    "SELECT num, revision, archived_at_ms, detail_purged FROM tickets WHERE key = ?1";
const TICKET_PURGE_TRIGGERS: [&str; 3] = [
    "tickets_archived_at_set",
    "tickets_archived_at_cleared",
    "tickets_archived_at_inserted",
];

#[test]
fn old_tickets_get_their_archive_instant_backfilled_and_keep_rows_indexes_and_triggers() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..TICKET_PURGE_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, TICKET_PURGE_MIGRATION_INDEX)
        .unwrap();
    for (key, archived, data) in [("A-1", 1, "not json"), ("B-2", 0, r#"{"key":"B-2"}"#)] {
        connection
            .execute(
                SEED_ARCHIVABLE_TICKET,
                rusqlite::params![key, archived, data],
            )
            .unwrap();
    }
    connection
        .execute(
            "INSERT INTO ticket_cold (ticket, body) SELECT num, 'body' FROM tickets WHERE key = 'A-1'",
            [],
        )
        .unwrap();
    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let nums: Vec<i64> = ["A-1", "B-2"]
        .iter()
        .map(|key| {
            connection
                .query_row("SELECT num FROM tickets WHERE key = ?1", [key], |row| {
                    row.get(0)
                })
                .unwrap()
        })
        .collect();

    migrate(&mut connection).unwrap();

    let read = |key: &str| -> (i64, i64, i64, i64) {
        connection
            .query_row(SELECT_ARCHIVE_COLUMNS, [key], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
    };
    let archived = read("A-1");
    assert_eq!((archived.0, archived.1, archived.3), (nums[0], 1, 0));
    assert!(archived.2 >= before, "{archived:?}");
    assert_eq!(read("B-2"), (nums[1], 1, 0, 0));
    let cold: String = connection
        .query_row(
            "SELECT body FROM ticket_cold WHERE ticket = ?1",
            [nums[0]],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(cold, "body");
    for index in TICKET_INDEXES.iter().chain(&["tickets_purgeable"]) {
        let found: i64 = connection
            .query_row(INDEX_EXISTS, [index], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{index}");
    }
    for trigger in TICKET_PURGE_TRIGGERS.iter().chain(&TICKET_TRIGGERS) {
        let found: i64 = connection
            .query_row(TRIGGER_EXISTS, [trigger], |row| row.get(0))
            .unwrap();
        assert_eq!(found, 1, "{trigger}");
    }
    connection
        .execute("UPDATE tickets SET archived = 1 WHERE key = 'B-2'", [])
        .unwrap();
    assert!(read("B-2").2 >= before);
    connection
        .execute("UPDATE tickets SET archived = 0 WHERE key = 'B-2'", [])
        .unwrap();
    assert_eq!(read("B-2").2, 0);
    connection.execute_batch("VACUUM").unwrap();
    assert_eq!(read("A-1").0, nums[0]);
}

#[test]
fn legacy_documents_get_their_partial_purge_index_and_keep_their_rows() {
    let mut connection = Connection::open_in_memory().unwrap();
    for script in &MIGRATIONS[..LEGACY_PURGE_MIGRATION_INDEX] {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, PRAGMA_USER_VERSION, LEGACY_PURGE_MIGRATION_INDEX)
        .unwrap();
    connection
        .execute(
            "INSERT INTO legacy_documents (kind, key, name, text, imported_at_ms) VALUES ('run', 'a', 'run-state.json', 'not json', 5)",
            [],
        )
        .unwrap();
    migrate(&mut connection).unwrap();
    let found: i64 = connection
        .query_row(INDEX_EXISTS, ["legacy_documents_purgeable"], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(found, 1);
    connection.execute_batch("VACUUM").unwrap();
    let rows: i64 = connection
        .query_row("SELECT COUNT(*) FROM legacy_documents", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(rows, 1);
}

#[test]
fn reads_do_not_block_behind_an_open_write_transaction_on_a_file_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = StateDb::shared(&db_path(dir.path())).unwrap();
    db.write(|tx| {
        tx.execute_batch(TABLE)?;
        tx.execute(INSERT, ["before"])?;
        Ok(())
    })
    .unwrap();
    let started = Arc::new(std::sync::Barrier::new(2));
    let release = Arc::new(std::sync::Barrier::new(2));
    let writer_db = Arc::clone(&db);
    let writer_started = Arc::clone(&started);
    let writer_release = Arc::clone(&release);
    let writer = std::thread::spawn(move || {
        writer_db
            .write(|tx| {
                tx.execute(INSERT, ["during"])?;
                writer_started.wait();
                writer_release.wait();
                Ok(())
            })
            .unwrap();
    });
    started.wait();
    assert_eq!(count(&db), 1);
    release.wait();
    writer.join().unwrap();
    assert_eq!(count(&db), 2);
}

#[test]
fn sessions_recent_index_serves_paged_cursor_without_temp_btree() {
    let db = StateDb::open_in_memory().unwrap();
    let plan: Vec<String> = db
        .read(|connection| {
            let mut statement = connection.prepare(
                "EXPLAIN QUERY PLAN SELECT id, started_at, data FROM sessions WHERE ticket_key IS NOT NULL AND (started_at, id) < (?1, ?2) ORDER BY started_at DESC, id DESC LIMIT 10",
            )?;
            let rows = statement
                .query_map(["2026-12-20", "z"], |row| row.get::<_, String>(3))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap();
    assert!(
        plan.iter().any(|detail| detail.contains("sessions_recent")),
        "{plan:?}"
    );
    assert!(
        !plan.iter().any(|detail| detail.contains("TEMP B-TREE")),
        "{plan:?}"
    );
}

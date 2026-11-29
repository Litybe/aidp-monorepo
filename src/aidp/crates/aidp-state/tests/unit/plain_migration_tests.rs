use super::*;
use crate::db::StateDb;
use crate::models::constants::import_state::{ATTEMPTS_PREFIX, FAILED_PREFIX};
use crate::models::constants::plain_path::*;

fn put(database: &StateDb, key: &str, value: &str) {
    database
        .write(|transaction| {
            transaction.execute(UPSERT_META, [key, value])?;
            Ok(())
        })
        .unwrap();
}

fn get(database: &StateDb, key: &str) -> Option<String> {
    database
        .read(|connection| {
            Ok(connection
                .query_row(SELECT_MARKER, [key], |row| row.get::<_, String>(0))
                .optional()?)
        })
        .unwrap()
}

fn reopen(path: &std::path::Path) -> StateDb {
    StateDb::open(path).unwrap()
}

fn insert_run(database: &StateDb, run_id: &str, run_dir: &str, vault: &str, data: &str) {
    database
        .write(|transaction| {
            transaction.execute(
                "INSERT INTO runs (run_id, pipeline_id, run_dir, workspace_root, vault_root, status, started_at, started_at_ms, updated_at_ms, data) VALUES (?1, 'p', ?2, ?2, ?3, 'done', 't', 1, 1, ?4)",
                rusqlite::params![run_id, run_dir, vault, data],
            )?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn every_path_keyed_prefix_is_listed() {
    for expected in [
        format!("{ATTEMPTS_PREFIX}{IMPORT_KIND_RUNS}"),
        format!("{ATTEMPTS_PREFIX}{IMPORT_KIND_FLOWS}"),
        format!("{FAILED_PREFIX}{IMPORT_KIND_RUNS}"),
        format!("{FAILED_PREFIX}{IMPORT_KIND_FLOWS}"),
    ] {
        assert!(
            PATH_KEYED_PREFIXES.contains(&expected.as_str()),
            "{expected}"
        );
    }
}

#[test]
fn verbatim_and_malformed_values_are_rewritten_once_and_only_once() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("state.db");
    {
        let database = reopen(&file);
        put(&database, META_VAULT_ROOT, r"\\?\C:\v\vault");
        put(
            &database,
            &format!("{META_RUNS_IMPORTED_PREFIX}UNC\\localhost\\D$\\t"),
            "2026",
        );
        put(
            &database,
            &format!("{META_FLOWS_REPORT_PREFIX}\\\\?\\UNC\\srv\\s\\v"),
            r#"{"seen":"\\\\?\\C:\\x"}"#,
        );
        insert_run(
            &database,
            "run-a",
            r"\\?\C:\v\vault\Pipelines\a",
            r"\\?\C:\v\vault",
            r#"{"run_dir":"\\\\?\\C:\\v\\vault\\Pipelines\\a","keep":"C:\\v"}"#,
        );
        database
            .write(|transaction| {
                for path in [r"\\?\C:\v\vault\TODO\a.md", r"C:\v\vault\TODO\a.md", r"UNC\h\s\b.md"] {
                    transaction.execute(
                        "INSERT INTO ticket_imported_notes (path, key, content_hash, archived, imported_at_ms) VALUES (?1, 'k', 'h', 0, 1)",
                        [path],
                    )?;
                }
                transaction.execute(UPSERT_META_DELETE, [META_PLAIN_PATHS_DONE])?;
                Ok(())
            })
            .unwrap();
    }
    let database = reopen(&file);
    assert_eq!(get(&database, META_VAULT_ROOT).unwrap(), r"C:\v\vault");
    assert_eq!(
        get(
            &database,
            &format!("{META_RUNS_IMPORTED_PREFIX}\\\\localhost\\D$\\t")
        )
        .unwrap(),
        "2026"
    );
    let report = get(
        &database,
        &format!("{META_FLOWS_REPORT_PREFIX}\\\\srv\\s\\v"),
    )
    .unwrap();
    assert!(report.contains(r"C:\\x") && !report.contains("?"));
    let (dir, vault, data): (String, String, String) = database
        .read(|connection| {
            Ok(
                connection.query_row("SELECT run_dir, vault_root, data FROM runs", [], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })?,
            )
        })
        .unwrap();
    assert_eq!(dir, r"C:\v\vault\Pipelines\a");
    assert_eq!(vault, r"C:\v\vault");
    assert!(data.contains(r"C:\\v\\vault\\Pipelines\\a") && !data.contains('?'));
    let mut notes: Vec<String> = database
        .read(|connection| {
            let mut statement = connection.prepare("SELECT path FROM ticket_imported_notes")?;
            let rows = statement
                .query_map([], |row| row.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            Ok(rows)
        })
        .unwrap();
    notes.sort();
    assert_eq!(notes, [r"C:\v\vault\TODO\a.md", r"\\h\s\b.md"]);
    assert_eq!(get(&database, META_PLAIN_PATHS_DONE).as_deref(), Some("1"));
    drop(database);

    let mut connection = rusqlite::Connection::open(&file).unwrap();
    assert_eq!(migrate_plain_paths(&mut connection).unwrap(), 0);
}

const UPSERT_META_DELETE: &str = "DELETE FROM meta WHERE key = ?1";

#[test]
fn the_cold_launch_data_of_a_run_is_respelled_plain_with_its_run() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("state.db");
    let database = reopen(&file);
    insert_run(&database, "run-a", r"\\?\C:\v\a", r"\\?\C:\v", "{}");
    database
        .write(|transaction| {
            transaction.execute(
                "INSERT INTO run_cold (run, request, state) SELECT num, ?2, ?3 FROM runs WHERE run_id = ?1",
                [
                    "run-a",
                    r#"{"workspace":"\\\\?\\C:\\v\\w"}"#,
                    r#"{"inputs":{"report":"\\\\?\\C:\\v\\r.md"}}"#,
                ],
            )?;
            transaction.execute(UPSERT_META_DELETE, [META_PLAIN_PATHS_DONE])?;
            Ok(())
        })
        .unwrap();
    drop(database);
    let database = reopen(&file);
    let (request, state): (String, String) = database
        .read(|connection| {
            Ok(
                connection.query_row("SELECT request, state FROM run_cold", [], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })?,
            )
        })
        .unwrap();
    assert_eq!(request, r#"{"workspace":"C:\\v\\w"}"#);
    assert_eq!(state, r#"{"inputs":{"report":"C:\\v\\r.md"}}"#);
}

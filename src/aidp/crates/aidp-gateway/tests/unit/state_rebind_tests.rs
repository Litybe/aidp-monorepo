use super::*;
use aidp_core::run::{RunState, StageState, StageStatus};
use aidp_testkit::TempWorkspace;
use aidp_tickets::store::TicketStore;
use std::fs;
use std::sync::Arc;

const RUN_ID: &str = "20260101-000000-aaaa";

#[test]
fn a_moved_vault_is_rebound_and_keeps_its_runs_and_markers() {
    let workspace = TempWorkspace::new("rebind-moved");
    let database = Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap());
    let old_vault = workspace.path().join("old-vault");
    let pipelines = old_vault.join("Pipelines");
    fs::create_dir_all(&pipelines).unwrap();
    TicketStore::open_with(&old_vault, database.clone()).unwrap();
    aidp_core::run::import_tree(&database, &pipelines).unwrap();
    let run_dir = pipelines.join("game").join("LOC-1").join(RUN_ID);
    let state = RunState {
        run_id: RUN_ID.into(),
        pipeline_id: "dev".into(),
        workspace_root: workspace.path().to_path_buf(),
        run_dir: run_dir.clone(),
        started_at: "2026-01-01T00:00:00+00:00".into(),
        vault_root: Some(old_vault.clone()),
        stages: vec![StageState {
            name: "plan".into(),
            status: StageStatus::Pending,
            ..Default::default()
        }],
        ..Default::default()
    };
    aidp_core::run::save_in(&database, &state, None).unwrap();

    let new_vault = workspace.path().join("new-vault");
    fs::rename(&old_vault, &new_vault).unwrap();
    let refusal = TicketStore::open_with(&new_vault, database.clone())
        .err()
        .unwrap();
    assert!(format!("{refusal:#}").contains("aidp state rebind"));

    let report = rebind(&database, &new_vault).unwrap();
    assert_eq!(report.runs_rewritten, 1);
    assert_eq!(report.markers_renamed, 2);
    TicketStore::open_with(&new_vault, database.clone()).unwrap();
    let moved = aidp_core::run::load_from(&database, RUN_ID).unwrap();
    assert!(moved.run_dir.starts_with(&new_vault));
    assert_eq!(moved.vault_root.as_deref(), Some(new_vault.as_path()));
    assert!(
        aidp_core::run::import_report(&database, &new_vault.join("Pipelines"))
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_target_that_is_not_a_directory_is_refused() {
    let workspace = TempWorkspace::new("rebind-missing");
    let database = StateDb::open_in(&workspace.path().join("state")).unwrap();
    assert!(rebind(&database, &workspace.path().join("nowhere")).is_err());
}

const INSERT_RUN: &str = "INSERT INTO runs (run_id, pipeline_id, run_dir, workspace_root, vault_root, status, started_at, started_at_ms, updated_at_ms, data, native) VALUES (?1, 'dev', ?2, ?3, ?4, 'running', 'x', 0, 0, ?5, ?6)";

fn insert_run(database: &StateDb, run_id: &str, dir: &str, vault: &str, data: &str) {
    database
        .write(|transaction| {
            transaction.execute(
                INSERT_RUN,
                rusqlite::params![run_id, dir, dir, vault, data, Option::<String>::None],
            )?;
            Ok(())
        })
        .unwrap();
}

fn run_row(database: &StateDb, run_id: &str) -> (String, String, i64) {
    database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT run_dir, data, revision FROM runs WHERE run_id = ?1",
                [run_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )?)
        })
        .unwrap()
}

fn bound_database(workspace: &TempWorkspace, vault: &str) -> StateDb {
    let database = StateDb::open_in(&workspace.path().join("state")).unwrap();
    database
        .write(|transaction| Ok(meta_set(transaction, META_VAULT_ROOT, vault)?))
        .unwrap();
    database
}

#[test]
fn a_new_root_that_extends_the_old_one_is_applied_once_and_siblings_are_left_alone() {
    let workspace = TempWorkspace::new("rebind-prefix");
    let old = workspace.path().join("Vault");
    let new = workspace.path().join("Vault-2");
    let sibling = workspace.path().join("Vault2");
    fs::create_dir_all(&new).unwrap();
    let database = bound_database(&workspace, &old.display().to_string());
    insert_run(
        &database,
        "run-a",
        &old.join("Pipelines").display().to_string(),
        &old.display().to_string(),
        &format!("{{\"run_dir\":\"{}\"}}", old.join("Pipelines").display()),
    );
    insert_run(
        &database,
        "run-b",
        &sibling.join("x").display().to_string(),
        &sibling.display().to_string(),
        &format!("{{\"run_dir\":\"{}\"}}", sibling.join("x").display()),
    );

    let first = rebind(&database, &new).unwrap();
    assert_eq!(first.runs_rewritten, 1);
    let (dir, data, revision) = run_row(&database, "run-a");
    assert_eq!(dir, new.join("Pipelines").display().to_string());
    assert!(data.contains(&new.join("Pipelines").display().to_string()));
    assert!(!data.contains("Vault-2-2"));
    assert_eq!(revision, 2);
    let (dir, data, revision) = run_row(&database, "run-b");
    assert_eq!(dir, sibling.join("x").display().to_string());
    assert!(data.contains("Vault2"));
    assert_eq!(revision, 1);

    let second = rebind(&database, &new).unwrap();
    assert_eq!(second.runs_rewritten, 0);
    assert_eq!(run_row(&database, "run-a").2, 2);
}

#[test]
fn a_new_root_nested_under_the_old_one_is_not_rewritten_twice() {
    let workspace = TempWorkspace::new("rebind-nested");
    let old = workspace.path().join("Vault");
    let new = old.join("inner");
    fs::create_dir_all(&new).unwrap();
    let database = bound_database(&workspace, &old.display().to_string());
    insert_run(
        &database,
        "run-a",
        &old.join("Pipelines").display().to_string(),
        &old.display().to_string(),
        "{}",
    );
    rebind(&database, &new).unwrap();
    rebind(&database, &new).unwrap();
    assert_eq!(
        run_row(&database, "run-a").0,
        new.join("Pipelines").display().to_string()
    );
}

#[test]
fn windows_paths_inside_json_are_rewritten_by_component_and_case_insensitive_drive() {
    let workspace = TempWorkspace::new("rebind-windows");
    let database = bound_database(&workspace, "D:\\AIDP\\Vault");
    let data = r#"{"run_dir":"D:\\AIDP\\Vault\\Pipelines\\x","other":"D:\\AIDP\\Vault2\\y","lower":"d:\\AIDP\\Vault","nested":{"list":["D:\\AIDP\\Vault\\a"]}}"#;
    insert_run(
        &database,
        "run-w",
        "D:\\AIDP\\Vault\\Pipelines\\x",
        "D:\\AIDP\\Vault\\",
        data,
    );
    database
        .write(|transaction| {
            let counts = rebind_to(transaction, "E:\\Data\\Vault-2\\")?;
            assert_eq!(counts.runs_rewritten, 1);
            let counts = rebind_to(transaction, "E:\\Data\\Vault-2")?;
            assert_eq!(counts.runs_rewritten, 0);
            Ok(())
        })
        .unwrap();
    let (dir, data, _) = run_row(&database, "run-w");
    assert_eq!(dir, "E:\\Data\\Vault-2\\Pipelines\\x");
    let value: serde_json::Value = serde_json::from_str(&data).unwrap();
    assert_eq!(value["run_dir"], "E:\\Data\\Vault-2\\Pipelines\\x");
    assert_eq!(value["other"], "D:\\AIDP\\Vault2\\y");
    assert_eq!(value["lower"], "E:\\Data\\Vault-2");
    assert_eq!(value["nested"]["list"][0], "E:\\Data\\Vault-2\\a");
}

#[test]
fn recorded_note_paths_follow_the_vault_and_report_markers_are_rewritten_as_json() {
    let workspace = TempWorkspace::new("rebind-notes");
    let database = bound_database(&workspace, "D:\\AIDP\\Vault");
    database
        .write(|transaction| {
            transaction.execute(
                "INSERT INTO ticket_imported_notes (path, key, content_hash, archived, imported_at_ms) VALUES ('D:\\AIDP\\Vault\\TODO\\a\\X-1.md', 'X-1', 'h', 0, 0)",
                [],
            )?;
            let marker = format!("{META_RUNS_REPORT_PREFIX}D:\\AIDP\\Vault\\Pipelines");
            transaction.execute(
                "INSERT INTO meta (key, value) VALUES (?1, ?2)",
                [marker.as_str(), r#"{"unreadable":[{"path":"D:\\AIDP\\Vault\\Pipelines\\bad.json"}]}"#],
            )?;
            let counts = rebind_to(transaction, "E:\\Moved")?;
            assert_eq!((counts.notes_rewritten, counts.markers_renamed), (1, 1));
            let moved: String = transaction.query_row(
                "SELECT value FROM meta WHERE key = ?1",
                [format!("{META_RUNS_REPORT_PREFIX}E:\\Moved\\Pipelines")],
                |row| row.get(0),
            )?;
            assert!(moved.contains(r"E:\\Moved\\Pipelines\\bad.json"));
            let path: String = transaction.query_row(
                "SELECT path FROM ticket_imported_notes",
                [],
                |row| row.get(0),
            )?;
            assert_eq!(path, "E:\\Moved\\TODO\\a\\X-1.md");
            Ok(())
        })
        .unwrap();
}

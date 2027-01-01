use super::*;
use aidp_core::models::run_state::{RunState, StageState, StageStatus};
use aidp_state::models::constants::plain_path::META_RUNS_REPORT_PREFIX;
use aidp_testkit::temp_workspace::TempWorkspace;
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
        run_dir,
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
        &serde_json::json!({ "run_dir": old.join("Pipelines").display().to_string() }).to_string(),
    );
    insert_run(
        &database,
        "run-b",
        &sibling.join("x").display().to_string(),
        &sibling.display().to_string(),
        &serde_json::json!({ "run_dir": sibling.join("x").display().to_string() }).to_string(),
    );

    let stored_new = aidp_state::vault_binding::normalize(&new);
    let first = rebind(&database, &new).unwrap();
    assert_eq!(first.runs_rewritten, 1);
    let (dir, data, revision) = run_row(&database, "run-a");
    assert_eq!(dir, stored_new.join("Pipelines").display().to_string());
    let parsed: serde_json::Value = serde_json::from_str(&data).unwrap();
    assert!(aidp_util::paths::same_path(
        parsed["run_dir"].as_str().unwrap(),
        &stored_new.join("Pipelines").display().to_string()
    ));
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
        aidp_state::vault_binding::normalize(&new)
            .join("Pipelines")
            .display()
            .to_string()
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

#[test]
fn windows_spellings_match_by_component_ignoring_case_and_separator_kind() {
    let workspace = TempWorkspace::new("rebind-spellings");
    let database = bound_database(&workspace, "D:\\AIDP\\Vault");
    let data = serde_json::json!({
        "slash": "D:/AIDP/Vault/x",
        "lower": "d:\\aidp\\vault\\x",
        "upper_root": "D:\\AIDP\\VAULT",
        "mixed": "d:/Aidp\\vault/deep/y",
        "sibling": "D:\\AIDP\\Vault-old\\z",
        "longer": "D:\\AIDP\\Vault2\\z",
        "prose": "opened D:\\AIDP\\Vault\\x yesterday",
        "D:/aidp/VAULT/key": "keyed",
        "nested": {"D:\\AIDP\\Vault\\inner": ["d:/aidp/vault"]},
    })
    .to_string();
    insert_run(
        &database,
        "run-s",
        "D:/AIDP/Vault/x",
        "d:\\aidp\\vault",
        &data,
    );
    database
        .write(|transaction| {
            assert_eq!(rebind_to(transaction, "E:\\Moved")?.runs_rewritten, 1);
            assert_eq!(rebind_to(transaction, "E:\\Moved")?.runs_rewritten, 0);
            Ok(())
        })
        .unwrap();
    let (dir, data, _) = run_row(&database, "run-s");
    assert_eq!(dir, "E:\\Moved/x");
    let value: serde_json::Value = serde_json::from_str(&data).unwrap();
    assert_eq!(value["slash"], "E:\\Moved/x");
    assert_eq!(value["lower"], "E:\\Moved\\x");
    assert_eq!(value["upper_root"], "E:\\Moved");
    assert_eq!(value["mixed"], "E:\\Moved/deep/y");
    assert_eq!(value["sibling"], "D:\\AIDP\\Vault-old\\z");
    assert_eq!(value["longer"], "D:\\AIDP\\Vault2\\z");
    assert_eq!(value["prose"], "opened D:\\AIDP\\Vault\\x yesterday");
    assert_eq!(value["E:\\Moved/key"], "keyed");
    assert_eq!(value["nested"]["E:\\Moved\\inner"][0], "E:\\Moved");
    assert!(value.get("D:/aidp/VAULT/key").is_none());
}

#[test]
fn unc_roots_match_with_either_separator_and_any_case() {
    let workspace = TempWorkspace::new("rebind-unc");
    let database = bound_database(&workspace, "\\\\Srv\\Share\\Vault");
    let data = serde_json::json!({
        "slash": "//srv/share/vault/x",
        "back": "\\\\SRV\\SHARE\\VAULT\\y",
        "sibling": "\\\\srv\\share\\vault-old\\z",
    })
    .to_string();
    insert_run(&database, "run-u", "//srv/share/vault/x", "x", &data);
    database
        .write(|transaction| {
            assert_eq!(rebind_to(transaction, "E:\\Moved")?.runs_rewritten, 1);
            Ok(())
        })
        .unwrap();
    let (dir, data, _) = run_row(&database, "run-u");
    assert_eq!(dir, "E:\\Moved/x");
    let value: serde_json::Value = serde_json::from_str(&data).unwrap();
    assert_eq!(value["slash"], "E:\\Moved/x");
    assert_eq!(value["back"], "E:\\Moved\\y");
    assert_eq!(value["sibling"], "\\\\srv\\share\\vault-old\\z");
}

#[test]
fn posix_roots_stay_exact_and_case_sensitive() {
    let workspace = TempWorkspace::new("rebind-posix");
    let database = bound_database(&workspace, "/data/Vault");
    let data = serde_json::json!({
        "same": "/data/Vault/x",
        "case": "/data/vault/x",
        "backslash": "/data/Vault\\x",
        "/data/Vault/key": 1,
    })
    .to_string();
    insert_run(&database, "run-p", "/data/Vault/x", "/data/Vault", &data);
    database
        .write(|transaction| {
            assert_eq!(rebind_to(transaction, "/mnt/Moved")?.runs_rewritten, 1);
            Ok(())
        })
        .unwrap();
    let (_, data, _) = run_row(&database, "run-p");
    let value: serde_json::Value = serde_json::from_str(&data).unwrap();
    assert_eq!(value["same"], "/mnt/Moved/x");
    assert_eq!(value["case"], "/data/vault/x");
    assert_eq!(value["/mnt/Moved/key"], 1);
    assert_eq!(value["backslash"], "/data/Vault\\x");
}

fn note_paths(database: &StateDb) -> Vec<String> {
    database
        .read(|connection| {
            let mut statement =
                connection.prepare("SELECT path FROM ticket_imported_notes ORDER BY path")?;
            let rows = statement
                .query_map([], |row| row.get(0))?
                .collect::<Result<Vec<String>, _>>()?;
            Ok(rows)
        })
        .unwrap()
}

fn rebind_text(database: &StateDb, new_root: &str) -> StateRebindReport {
    database
        .write(|transaction| rebind_to(transaction, new_root))
        .unwrap()
}

#[test]
fn a_unc_round_trip_leaves_no_stale_row_and_no_malformed_value() {
    let workspace = TempWorkspace::new("rebind-unc-round-trip");
    let drive_root = r"D:\a\Vault";
    let unc_root = r"\\localhost\D$\a\Vault";
    let database = bound_database(&workspace, drive_root);
    database
        .write(|transaction| {
            for name in ["a", "b"] {
                transaction.execute(
                    "INSERT INTO ticket_imported_notes (path, key, content_hash, archived, imported_at_ms) VALUES (?1, ?2, 'h', 0, 0)",
                    [format!(r"D:\a\Vault\TODO\svc\{name}.md"), name.to_string()],
                )?;
            }
            Ok(())
        })
        .unwrap();
    insert_run(
        &database,
        "run-r",
        r"D:\a\Vault\Pipelines\x",
        drive_root,
        r#"{"run_dir":"D:\\a\\Vault\\Pipelines\\x"}"#,
    );

    let out = rebind_text(&database, r"\\?\UNC\localhost\D$\a\Vault");
    assert_eq!((out.notes_rewritten, out.runs_rewritten), (2, 1));
    assert_eq!(out.new_root, unc_root);
    assert_eq!(
        note_paths(&database),
        [
            r"\\localhost\D$\a\Vault\TODO\svc\a.md",
            r"\\localhost\D$\a\Vault\TODO\svc\b.md"
        ]
    );
    assert_eq!(
        run_row(&database, "run-r").0,
        r"\\localhost\D$\a\Vault\Pipelines\x"
    );

    let back = rebind_text(&database, r"\\?\D:\a\Vault");
    assert_eq!((back.notes_rewritten, back.runs_rewritten), (2, 1));
    assert_eq!(back.new_root, drive_root);
    assert_eq!(
        note_paths(&database),
        [r"D:\a\Vault\TODO\svc\a.md", r"D:\a\Vault\TODO\svc\b.md"]
    );
    let (dir, data, _) = run_row(&database, "run-r");
    assert_eq!(dir, r"D:\a\Vault\Pipelines\x");
    assert!(!data.contains("UNC") && !data.contains('?'));
}

#[test]
fn a_database_holding_the_malformed_or_verbatim_spelling_is_still_rebound() {
    let workspace = TempWorkspace::new("rebind-legacy-spellings");
    let database = bound_database(&workspace, r"UNC\localhost\D$\t\vault");
    database
        .write(|transaction| {
            for path in [
                r"UNC\localhost\D$\t\vault\TODO\a.md",
                r"\\?\UNC\localhost\D$\t\vault\TODO\b.md",
            ] {
                transaction.execute(
                    "INSERT INTO ticket_imported_notes (path, key, content_hash, archived, imported_at_ms) VALUES (?1, ?1, 'h', 0, 0)",
                    [path],
                )?;
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(rebind_text(&database, r"D:\t\vault").notes_rewritten, 2);
    assert_eq!(
        note_paths(&database),
        [r"D:\t\vault\TODO\a.md", r"D:\t\vault\TODO\b.md"]
    );
}

#[test]
fn verbatim_spellings_inside_escaped_json_are_rewritten_and_read_back_as_values() {
    let mapping = Mapping::new("D:\\AIDP\\Vault", "E:\\Moved");
    let text =
        r#"{"run_dir":"\\\\?\\D:\\AIDP\\Vault\\Pipelines\\x","other":"D:\\AIDP\\Vault2\\y"}"#;
    let moved = aidp_state::path_rewrite::rewrite_json(text, &|value| mapping.value(value))
        .expect("the verbatim value moves");
    assert!(
        !moved.contains("E:\\Moved\\Pipelines"),
        "raw text holds escaped backslashes: {moved}"
    );
    let value: serde_json::Value = serde_json::from_str(&moved).unwrap();
    assert!(aidp_util::paths::same_path(
        value["run_dir"].as_str().unwrap(),
        "E:\\Moved\\Pipelines\\x"
    ));
    assert_eq!(value["other"], "D:\\AIDP\\Vault2\\y");
}

#[test]
fn a_rebind_moves_the_paths_of_the_cold_launch_data_too() {
    let workspace = TempWorkspace::new("rebind-cold");
    let database = Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap());
    let old_vault = workspace.path().join("old-vault");
    fs::create_dir_all(&old_vault).unwrap();
    TicketStore::open_with(&old_vault, database.clone()).unwrap();
    let mut state = RunState {
        run_id: RUN_ID.into(),
        pipeline_id: "dev".into(),
        workspace_root: workspace.path().to_path_buf(),
        run_dir: old_vault.join("Pipelines").join(RUN_ID),
        started_at: "2026-01-01T00:00:00+00:00".into(),
        vault_root: Some(old_vault.clone()),
        stages: vec![StageState {
            name: "plan".into(),
            status: StageStatus::Pending,
            ..Default::default()
        }],
        ..Default::default()
    };
    state.inputs.insert(
        "report".into(),
        serde_json::json!(old_vault.join("report.md").to_string_lossy()),
    );
    let view = serde_json::json!({
        "runId": RUN_ID,
        "request": {"vault": old_vault.to_string_lossy(), "templateId": "dev"},
    });
    let native = aidp_core::models::run_record::NativeColumns {
        status: "running".into(),
        is_final: false,
        ended_at: None,
        json: view.to_string(),
    };
    aidp_core::run::save_in(&database, &state, Some(&native)).unwrap();

    let new_vault = workspace.path().join("new-vault");
    fs::rename(&old_vault, &new_vault).unwrap();
    let report = rebind(&database, &new_vault).unwrap();
    assert_eq!(report.runs_rewritten, 1);

    let moved = aidp_core::run::find(&database, RUN_ID).unwrap().unwrap();
    let request: serde_json::Value =
        serde_json::from_str(moved.native.as_deref().unwrap()).unwrap();
    assert_eq!(
        request["request"]["vault"],
        new_vault.to_string_lossy().as_ref()
    );
    assert_eq!(
        moved.state.inputs["report"],
        serde_json::json!(new_vault.join("report.md").to_string_lossy())
    );
    let leftover: i64 = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT COUNT(*) FROM run_cold WHERE request LIKE '%old-vault%' OR state LIKE '%old-vault%'",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(leftover, 0);
}

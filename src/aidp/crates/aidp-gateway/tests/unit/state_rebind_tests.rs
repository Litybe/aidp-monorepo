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

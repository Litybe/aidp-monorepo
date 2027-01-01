//! A doctor pass over a paused art run found in the database: the second pass reads no run folder
//! and runs a bounded number of statements.

use crate::doctor_flow::{world_full, Investigation, MALFORMED_REPLY};
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::run_record::NativeColumns;
use aidp_core::models::run_state::{RunState, StageState, StageStatus};
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::native_stage_view::NativeStageView;

const RUN_ID: &str = "20261109-110000-art1";
const TEMPLATE: &str = "art-produce";
const STAGE: &str = "art";
const REPLY_FILE: &str = "reply.md";
const REPLY_TEXT: &str = "429 rate limit reached";
const PASS_STATEMENT_BUDGET: usize = 6;

fn paused_art_run(root: &std::path::Path) -> (RunState, NativeRunView) {
    let started_at = aidp_util::time::iso_millis(chrono::Utc::now() - chrono::Duration::hours(1));
    let run_dir = root.join("art-run");
    let stage_dir = run_dir.join(STAGE);
    std::fs::create_dir_all(&stage_dir).unwrap();
    std::fs::write(stage_dir.join(REPLY_FILE), REPLY_TEXT).unwrap();
    let state = RunState {
        run_id: RUN_ID.into(),
        pipeline_id: TEMPLATE.into(),
        workspace_root: root.to_path_buf(),
        run_dir: run_dir.clone(),
        started_at: started_at.clone(),
        stages: vec![StageState {
            name: STAGE.into(),
            status: StageStatus::Cancel,
            ..Default::default()
        }],
        ..Default::default()
    };
    let view = NativeRunView {
        run_id: RUN_ID.into(),
        template_id: TEMPLATE.into(),
        status: RunStatus::Paused,
        reason: Some("art: failed".into()),
        workspace: root.to_path_buf(),
        run_dir,
        request: StartNativeRun {
            template_id: TEMPLATE.into(),
            ..StartNativeRun::default()
        },
        pending_gate: None,
        started_at,
        ended_at: None,
        plan: Vec::new(),
        stages: vec![NativeStageView::pending(STAGE)],
        autonomous: true,
        assumptions: Vec::new(),
        escalations: Vec::new(),
        detail_purged: false,
    };
    (state, view)
}

#[test]
fn the_second_doctor_pass_over_a_paused_art_run_lists_no_folder_and_runs_few_statements() {
    let world = world_full(
        "doctor-idle-pass",
        Investigation::Broken,
        0,
        MALFORMED_REPLY,
        &[],
    );
    let database =
        aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(world.root.state_dir()))
            .unwrap();
    let (state, view) = paused_art_run(world.root.path());
    let columns = NativeColumns {
        status: "paused".into(),
        is_final: false,
        ended_at: None,
        json: serde_json::to_string(&view).unwrap(),
    };
    aidp_core::run::save_in(&database, &state, Some(&columns)).unwrap();

    world.doctor.tick();
    let stored = world.native.get(RUN_ID).expect("the paused run is listed");

    std::fs::remove_dir_all(&view.run_dir).unwrap();
    aidp_state::statement_trace::start();
    world.doctor.tick();
    let statements = aidp_state::statement_trace::finish();

    assert!(
        statements.len() <= PASS_STATEMENT_BUDGET,
        "{} statements in the second pass: {statements:#?}",
        statements.len()
    );
    assert!(
        world.doctor.run_text(&stored).contains(REPLY_TEXT),
        "the second pass listed the run folder again"
    );
}

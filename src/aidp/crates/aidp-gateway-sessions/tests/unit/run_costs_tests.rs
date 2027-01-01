use super::*;
use aidp_core::models::{
    enums::{complexity_bucket::ComplexityBucket, usage_source::UsageSource},
    run_state::{RunState, StageState, StageStatus, StageUsage},
};
use aidp_testkit::temp_workspace::TempWorkspace;
use std::path::PathBuf;

const KEY: &str = "GH-9";

fn staged(name: &str, model: &str, input: u64) -> StageState {
    StageState {
        name: name.into(),
        status: StageStatus::Success,
        usage: Some(StageUsage {
            input,
            output: 1,
            cache_creation: 2,
            cache_read: 3,
            model: Some(model.into()),
            agent_type: None,
            model_pinned: None,
            bucket: ComplexityBucket::default(),
            cost_usd: None,
            pricing_version: None,
            source: UsageSource::default(),
            tool_calls: None,
        }),
        ..StageState::default()
    }
}

fn seed(vault: &Path, repo: &str, run_id: &str, pipeline: &str, route: Option<&str>) {
    let mut state = RunState {
        run_id: run_id.into(),
        pipeline_id: pipeline.into(),
        run_dir: PathBuf::from("/nonexistent").join(run_id),
        workspace_root: vault.to_path_buf(),
        started_at: "2026-11-10T10:00:00+00:00".into(),
        repo: Some(repo.into()),
        feature: Some(KEY.into()),
        stages: vec![staged("plan", "sonnet", 10), staged("code", "opus", 20)],
        ..RunState::default()
    };
    if let Some(route) = route {
        state.inputs.insert("route".into(), route.into());
    }
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(vault).unwrap();
    aidp_core::run::save_in(&database, &state, None).unwrap();
}

#[test]
fn stage_rows_come_from_sql_and_the_runs_need_no_directory() {
    let vault = TempWorkspace::new("run-costs-stages");
    seed(vault.path(), "game", "20261109-000000-aaaa", "dev", None);
    seed(vault.path(), "game", "20261110-000000-bbbb", "dev", None);
    let costs = RunCosts::open(Some(vault.path()));
    let rows = costs.stage_rows(KEY);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].run_id, "20261110-000000-bbbb");
    assert_eq!(rows[0].stage, "plan");
    assert_eq!(rows[0].tokens.input, 10);
    assert_eq!(rows[0].tokens.cache_read, 3);
    assert!(costs.stage_rows("GH-other").is_empty());
}

#[test]
fn the_route_is_the_input_then_the_pipeline_and_the_newest_run_wins() {
    let vault = TempWorkspace::new("run-costs-route");
    seed(
        vault.path(),
        "game",
        "20261109-000000-aaaa",
        "dev",
        Some("code"),
    );
    seed(
        vault.path(),
        "game",
        "20261110-000000-bbbb",
        "art-produce",
        Some("art"),
    );
    let costs = RunCosts::open(Some(vault.path()));
    assert_eq!(costs.route_of(KEY).as_deref(), Some("art"));
    assert_eq!(
        costs.route_of_run(KEY, "20261109-000000-aaaa").as_deref(),
        Some("code")
    );
    assert_eq!(costs.route_of_run(KEY, "missing"), None);
}

#[test]
fn an_empty_vault_path_reads_nothing() {
    let costs = RunCosts::open(None);
    assert!(costs.stage_rows(KEY).is_empty());
    assert_eq!(costs.route_of(KEY), None);
    assert!(costs.latest_balance().is_none());
}

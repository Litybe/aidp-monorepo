use super::CommandOutput;
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};

use aidp_core::models::run_record::RunFilter;
use aidp_core::run::{INPUT_JIRA_KEY, INPUT_TARGET};

pub struct StatusArgs {
    pub format: Option<aidp_core::Format>,
    pub workspace_root: Option<PathBuf>,
}

#[derive(serde::Serialize)]
struct RunSummary {
    run_id: String,
    pipeline_id: String,
    target: Option<String>,
    overall_status: String,
    current_stage: Option<String>,
    stages_total: usize,
    stages_done: usize,
    started_at: String,
}

pub fn run(ctx: &Ctx, args: StatusArgs) -> anyhow::Result<CommandOutput> {
    let workspace = ctx.cwd_or(args.workspace_root);
    let mut runs = collect_runs(&workspace);
    runs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    runs.dedup_by(|a, b| a.run_id == b.run_id);
    let rendered = crate::output::render_value(
        args.format.unwrap_or_default(),
        &serde_json::to_value(&runs)?,
    )?;
    Ok(CommandOutput::text(rendered))
}

/// Every run of this repo (vault layout) and every legacy run of this workspace, from the
/// state database.
fn collect_runs(workspace: &Path) -> Vec<RunSummary> {
    let vault = aidp_core::vault::resolve(None, workspace);
    let Ok(database) = aidp_core::run::database_for(
        vault.as_ref().map(|resolved| resolved.root.as_path()),
        workspace,
    ) else {
        return Vec::new();
    };
    let mut filters = vec![RunFilter {
        workspace_root: Some(workspace.to_string_lossy().into_owned()),
        ..RunFilter::default()
    }];
    if vault.is_some() {
        filters.push(RunFilter {
            repo: Some(aidp_core::vault::repo_segment(workspace)),
            ..RunFilter::default()
        });
    }
    filters
        .iter()
        .filter_map(|filter| aidp_core::run::list(&database, filter).ok())
        .flatten()
        .filter_map(|record| summarize_run(record.state))
        .collect()
}

fn summarize_run(run_state: aidp_core::run::RunState) -> Option<RunSummary> {
    let run_id = run_state.run_id.clone();
    let stages_done = run_state
        .stages
        .iter()
        .filter(|s| {
            matches!(
                s.status,
                aidp_core::run::StageStatus::Success
                    | aidp_core::run::StageStatus::Cancel
                    | aidp_core::run::StageStatus::Skipped
            )
        })
        .count();
    let current_stage = run_state
        .stages
        .iter()
        .find(|s| matches!(s.status, aidp_core::run::StageStatus::InProgress))
        .map(|s| s.name.clone())
        .or_else(|| {
            run_state
                .stages
                .iter()
                .find(|s| matches!(s.status, aidp_core::run::StageStatus::Pending))
                .map(|s| s.name.clone())
        });
    let overall = aidp_core::run::overall_status(&run_state);
    let target = run_state
        .inputs
        .get(INPUT_TARGET)
        .or_else(|| run_state.inputs.get(INPUT_JIRA_KEY))
        .and_then(|value| value.as_str())
        .map(|s| s.to_string());
    Some(RunSummary {
        run_id,
        pipeline_id: run_state.pipeline_id,
        target,
        overall_status: overall.skill_word().to_string(),
        current_stage,
        stages_total: run_state.stages.len(),
        stages_done,
        started_at: run_state.started_at,
    })
}

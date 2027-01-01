//! Folding a Workflow result into the persisted run state.

use super::cost::attach_cost;
use super::db::update_state;
use super::fold::{fold_workflow_result, plan_accounting_anomalies};
use super::RunState;
use crate::clock::SystemClock;
use crate::cost::PriceTable;
use crate::git::GitCli;
use crate::id::SystemIdGen;
use crate::models::enums::workflow_status::WorkflowStatus;
use crate::models::run_state::RunPorts;
use crate::pipeline;
use crate::plan::TaskStatus;
use crate::usage_reader::{NoUsage, UsageReader};
use anyhow::Context;

/// Adds the plan schedules resolved by `aidp workflow emit` to `state`, keeping the task
/// outcomes already recorded; nothing is persisted.
pub fn merge_plan_schedules(state: &mut RunState, schedules: Vec<crate::plan::ScheduleState>) {
    for mut fresh in schedules {
        if let Some(prev) = state.plan_schedules.get(&fresh.stage) {
            carry_over_task_outcomes(prev, &mut fresh);
        }
        state.plan_schedules.insert(fresh.stage.clone(), fresh);
    }
}

/// Persist the plan schedules resolved by `aidp workflow emit` (pass 2 of a `plan_tasks:`
/// stage).
pub fn record_plan_schedules(
    state: &mut RunState,
    schedules: Vec<crate::plan::ScheduleState>,
) -> anyhow::Result<()> {
    update_state(state, |fresh| {
        merge_plan_schedules(fresh, schedules);
        Ok(())
    })
}

/// Copy the outcomes already recorded in `prev` onto the freshly compiled `fresh` schedule,
/// task by task (matched on id).
pub fn carry_over_task_outcomes(
    prev: &crate::plan::ScheduleState,
    fresh: &mut crate::plan::ScheduleState,
) {
    for t in fresh.tasks.iter_mut() {
        if let Some(old) = prev.tasks.iter().find(|o| o.id == t.id) {
            if old.status != TaskStatus::Pending {
                t.status = old.status.clone();
                t.tokens_used = old.tokens_used;
            }
        }
    }
}

/// Fold a Workflow result object back into run-state so `aidp run summary` / `status` reflect
/// a completed v7 run.
#[tracing::instrument(skip_all, fields(run_id = %state.run_id))]
pub fn reconcile(state: &mut RunState, result: &serde_json::Value) -> anyhow::Result<Vec<String>> {
    reconcile_reading(state, result, &NoUsage)
}

/// [`reconcile`] reading each stage's usage from `usage`, the provider's transcript reader.
pub fn reconcile_reading(
    state: &mut RunState,
    result: &serde_json::Value,
    usage: &dyn UsageReader,
) -> anyhow::Result<Vec<String>> {
    let clock = SystemClock;
    let ids = SystemIdGen;
    let git = GitCli;
    let prices = PriceTable::from_env_or_embedded();
    let ports = RunPorts {
        clock: &clock,
        ids: &ids,
        git: &git,
        prices: &prices,
        usage,
        runner: &*crate::host_runner::current(),
    };
    reconcile_with(state, result, &ports)
}

/// The run's pipeline, `None` when its file is gone; one that is there but does not load is an
/// error, since folding without it would mark finished loops skipped.
fn run_pipeline(state: &RunState) -> anyhow::Result<Option<pipeline::Pipeline>> {
    match pipeline::load(&state.pipeline_path) {
        Ok(pipe) => Ok(Some(pipe)),
        Err(_) if matches!(state.pipeline_path.try_exists(), Ok(false)) => Ok(None),
        Err(error) => Err(error).with_context(|| {
            format!(
                "cannot reconcile without the run's pipeline {}",
                state.pipeline_path.display()
            )
        }),
    }
}

/// [`reconcile`] with its clock/git/pricing ports injected — see [`RunPorts`]. The slow work (disk,
/// git, transcripts) runs on a copy; the stored state is then folded and given its results in one
/// transaction, so a concurrent writer's change to the run is kept.
pub fn reconcile_with(
    original: &mut RunState,
    result: &serde_json::Value,
    ports: &RunPorts,
) -> anyhow::Result<Vec<String>> {
    let finished = WorkflowStatus::from_result(result) == Some(WorkflowStatus::Done);
    let pipe = run_pipeline(original)?;

    let loop_containers: Vec<String> = pipe
        .as_ref()
        .map(|p| {
            p.stages
                .iter()
                .filter(|s| s.is_loop())
                .map(|s| s.name.clone())
                .collect()
        })
        .unwrap_or_default();

    let mut scratch = fold_workflow_result(original, result, &loop_containers);
    let state = &mut scratch;

    for stage in state.stages.iter_mut() {
        if stage.outputs.is_empty() {
            continue;
        }
        stage.verification = crate::verify::verify_outputs(stage)
            .into_iter()
            .map(|v| format!("{}: {}", v.path.display(), v.signals.join(", ")))
            .collect();
    }

    let mut unverifiable = Vec::new();
    if let Some(base_sha) = &state.base_sha {
        match ports.git.changed(&state.workspace_root, base_sha) {
            Ok(paths) => {
                state.vault_leaks = crate::vault_leak::detect(&paths, state.vault_root.is_some());
            }
            Err(error) => unverifiable.push(format!("vault leaks not verifiable: {error}")),
        }
    }

    if finished {
        const COMMIT_LOG_WINDOW: usize = 50;
        if let Some(head) = ports.git.head(&state.workspace_root) {
            state.head_sha_end = Some(head);
        }
        if let Ok(commits) = ports
            .git
            .log(&state.workspace_root, COMMIT_LOG_WINDOW, None)
        {
            state.commits = commits.into_iter().map(|c| c.sha).collect();
        }

        let verify_scope = pipe
            .as_ref()
            .map(|p| p.settings.verify_scope)
            .unwrap_or(true);
        if verify_scope {
            match crate::scope::verify_run_with(state, ports.git) {
                Ok(violations) => state.scope_violations = violations,
                Err(error) => unverifiable.push(format!("scope not verifiable: {error}")),
            }
        }
    }

    attach_cost(state, ports);

    let computed = scratch;
    let committed_result = result.clone();
    update_state(original, |fresh| {
        let mut folded = fold_workflow_result(fresh, &committed_result, &loop_containers);
        for stage in folded.stages.iter_mut() {
            if let Some(done) = computed.stages.iter().find(|s| s.name == stage.name) {
                stage.verification = done.verification.clone();
                stage.usage = done.usage.clone();
                stage.duration_ms = done.duration_ms;
            }
        }
        folded.vault_leaks = computed.vault_leaks.clone();
        if finished {
            folded.head_sha_end = computed.head_sha_end.clone().or(folded.head_sha_end);
            folded.commits = computed.commits.clone();
            folded.scope_violations = computed.scope_violations.clone();
        }
        folded.cost = computed.cost.clone();
        *fresh = folded;
        Ok(())
    })?;
    if finished {
        crate::obsidian::refresh_knowledge_of_run(original);
    }
    let mut anomalies = plan_accounting_anomalies(original);
    anomalies.extend(unverifiable);
    Ok(anomalies)
}

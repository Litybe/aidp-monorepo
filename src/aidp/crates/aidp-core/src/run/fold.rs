//! Pure fold of a Workflow result object into a run state.

use crate::models::enums::envelope_status::EnvelopeStatus;
use crate::models::enums::workflow_status::WorkflowStatus;
use crate::models::run_state::{RunState, StageStatus};
use crate::models::stage_envelope::StageEnvelope;
use crate::models::workflow_result::WorkflowResult;
use crate::plan::TaskStatus;
use crate::run::row::row_name;
use std::path::PathBuf;

type ResultMap = serde_json::Map<String, serde_json::Value>;

/// Returns `state` with `result` folded in: workflow status, guard findings, per-stage and
/// plan-task outcomes. It reads no disk, no clock and no process.
pub fn fold_workflow_result(
    state: &RunState,
    result: &serde_json::Value,
    loop_containers: &[String],
) -> RunState {
    let result = WorkflowResult::of(result);
    let mut folded = state.clone();
    let finished =
        result.status.as_deref().map(WorkflowStatus::parse) == Some(WorkflowStatus::Done);
    if let Some(status) = result.status {
        folded.last_workflow_status = Some(status);
    }
    let results = result.results.as_ref();

    if let Some(guard_findings) = result.guard_findings {
        folded.guard_findings = guard_findings;
    }

    fold_stage_outcomes(&mut folded, results, loop_containers, finished);
    fold_plan_task_outcomes(&mut folded, results, finished);
    folded
}

/// Envelope status of a reply, `Completed` when the reply names none.
fn envelope_status(env: &StageEnvelope) -> EnvelopeStatus {
    env.status
        .as_deref()
        .map_or(EnvelopeStatus::Completed, EnvelopeStatus::parse)
}

/// Applies each stage's envelope from `results`, and settles the stages that have none once the
/// run is finished.
fn fold_stage_outcomes(
    state: &mut RunState,
    results: Option<&ResultMap>,
    loop_containers: &[String],
    finished: bool,
) {
    for stage in state.stages.iter_mut() {
        if let Some(env) = results.and_then(|m| m.get(&stage.name)) {
            let env = StageEnvelope::of(env);
            stage.status = if envelope_status(&env).is_success() {
                StageStatus::Success
            } else {
                StageStatus::Cancel
            };
            stage.skills_not_loaded = missing_skills(&env, results, &stage.name);
            if let Some(metrics) = env.metrics {
                if let Some(t) = metrics.tokens_used {
                    stage.tokens_used = Some(t);
                }
                if let Some(d) = metrics.duration_ms {
                    stage.duration_ms = Some(d);
                }
            }
            for (k, v) in env.outputs.into_iter().flatten() {
                if let Some(p) = v.as_str() {
                    stage.outputs.insert(k, PathBuf::from(p));
                }
            }
            if let Some(s) = env.summary {
                let s = s.trim();
                if !s.is_empty() {
                    stage.summary = Some(s.to_string());
                }
            }
            let follow_ups = trimmed_texts(env.follow_ups);
            if !follow_ups.is_empty() {
                stage.follow_ups = follow_ups;
            }
        } else if loop_containers.contains(&stage.name) {
            if finished && stage.status == StageStatus::Pending {
                stage.status = StageStatus::Success;
            }
        } else if finished && stage.status == StageStatus::Pending {
            stage.status = StageStatus::Skipped;
        }
    }
}

/// Applies each plan task's envelope (`<stage>#<task_id>`) from `results`.
fn fold_plan_task_outcomes(state: &mut RunState, results: Option<&ResultMap>, finished: bool) {
    for sched in state.plan_schedules.values_mut() {
        for t in sched.tasks.iter_mut() {
            let key = row_name(&sched.stage, &t.id);
            let Some(env) = results.and_then(|m| m.get(&key)) else {
                if finished && t.status == TaskStatus::Pending {
                    t.status = TaskStatus::Skipped;
                }
                continue;
            };
            let env = StageEnvelope::of(env);
            let status = envelope_status(&env);
            t.status = if status.is_success() {
                TaskStatus::Success
            } else {
                TaskStatus::from(env.status.as_deref().unwrap_or(status.as_str()))
            };
            if let Some(n) = env.metrics.and_then(|m| m.tokens_used) {
                t.tokens_used = Some(n);
            }
        }
    }
}

/// True when the stage succeeded yet none of its plan tasks has a recorded outcome.
pub(super) fn plan_task_accounting_is_inconsistent(
    state: &RunState,
    sched: &crate::plan::ScheduleState,
) -> bool {
    if sched.tasks.is_empty() {
        return false;
    }
    let stage_succeeded = state
        .stages
        .iter()
        .any(|s| s.name == sched.stage && s.status == StageStatus::Success);
    stage_succeeded && !sched.tasks.iter().any(|t| t.status == TaskStatus::Success)
}

/// Every plan-driven stage whose task accounting contradicts its own outcome.
pub fn plan_accounting_anomalies(state: &RunState) -> Vec<String> {
    state
        .plan_schedules
        .values()
        .filter(|sched| plan_task_accounting_is_inconsistent(state, sched))
        .map(|sched| {
            format!(
                "plan `{stage}`: stage `{stage}` succeeded, yet 0/{n} of its task(s) recorded an outcome \
                 — the Workflow result carried no `{stage}#<task_id>` key. This is a reporting failure, \
                 not a work failure: read what the run actually produced before re-running anything. \
                 Likeliest causes — the result was piped in still wrapped in its enclosing envelope \
                 (`reconcile` wants the workflow object itself, i.e. `.result`), or the emitted script \
                 did not record per-task results for this stage.",
                stage = sched.stage,
                n = sched.tasks.len(),
            )
        })
        .collect()
}

/// The non-blank strings of a list, trimmed.
fn trimmed_texts(items: Option<Vec<serde_json::Value>>) -> Vec<String> {
    items
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::trim).map(str::to_string))
        .filter(|s| !s.is_empty())
        .collect()
}

/// Reads the `signals.skills_not_loaded` list of one reply envelope.
fn skills_from_envelope(env: &StageEnvelope) -> Vec<String> {
    trimmed_texts(
        env.signals
            .as_ref()
            .and_then(|signals| signals.skills_not_loaded.clone()),
    )
}

/// Skills a stage failed to load: its own, then each plan task's as `<task>: <skill>`.
/// Deduplicated, in result order.
fn missing_skills(
    env: &StageEnvelope,
    results: Option<&ResultMap>,
    stage_name: &str,
) -> Vec<String> {
    let mut missing = skills_from_envelope(env);
    let prefix = row_name(stage_name, "");
    for (key, task_env) in results.into_iter().flatten() {
        let Some(task_id) = key.strip_prefix(&prefix) else {
            continue;
        };
        for skill in skills_from_envelope(&StageEnvelope::of(task_env)) {
            let entry = format!("{task_id}: {skill}");
            if !missing.contains(&entry) {
                missing.push(entry);
            }
        }
    }
    missing
}

#[cfg(test)]
#[path = "../../tests/unit/run_fold_tests.rs"]
mod tests;

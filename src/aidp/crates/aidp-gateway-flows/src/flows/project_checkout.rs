//! Flows with `workspace: project` run in the main checkout of the project, on the branch of the
//! ticket, with no worktree. One run at a time holds the project's `unity-editor` resource, from
//! `git.checkout` until the checkout is given back (`git.restore`, in the flow or by the daemon
//! when the run ends). The hold is derived from the run state, like every resource.

use super::Executor;
use crate::models::constants::project_checkout::{
    CHECKOUT_BLOCKED_DEFAULT, CHECKOUT_BLOCKED_PREFIX, CHECKOUT_UNEXPECTED, OUTPUT_BLOCKED,
    OUTPUT_MESSAGE, PIPELINES_WITHOUT_CHECKOUT, STATE_UNREADABLE,
};
use crate::models::enums::CheckoutState;
use crate::models::ActionJob;
use crate::prs::TICKET_BRANCH_PREFIXES;
use aidp_flows::models::constants::manual::PUBLISH_ACTION as ACTION_GIT_PUSH;
use aidp_flows::models::constants::resource;
use aidp_flows::models::enums::WorkspaceMode;
use aidp_flows::{machine::MANUAL_PREFIX, ActionOutcome, FlowState, FlowStatus, StepStatus};
use aidp_gateway_base::models::action_context::ActionContext;
use aidp_gateway_base::models::constants::flow_actions::{
    ACTION_GIT_CHECKOUT, ACTION_GIT_RESTORE, ACTION_UNITY_RESTORE, ACTION_UNITY_SYNC,
};
use aidp_unity::models::enums::Acquire;
use aidp_util::sync::lock;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(test)]
#[path = "../../tests/unit/project_checkout_tests.rs"]
mod tests;

/// Marker in `effects_applied`: the checkout was given back, the resource is free.
pub(super) const RELEASED_MARKER: &str = "project-checkout:released";
/// Effect id of the restore the daemon runs when a run ends.
const END_RESTORE_EFFECT: &str = "manual-end-restore";

/// True for a run that works in the project's main checkout.
pub(super) fn is_project_flow(state: &FlowState) -> bool {
    state.def.workspace == Some(WorkspaceMode::Project)
}

fn is_checkout_action(action: &str) -> bool {
    action == ACTION_GIT_CHECKOUT || action == ACTION_UNITY_SYNC
}

fn is_restore_action(action: &str) -> bool {
    action == ACTION_GIT_RESTORE || action == ACTION_UNITY_RESTORE
}

fn needs_checkout(action: &str) -> bool {
    is_checkout_action(action) || action == ACTION_GIT_PUSH
}

/// False for the pipelines that merge in their own worktree: they never wait for the resource
/// and never touch the main checkout.
pub(super) fn needs_main_checkout(template: &str) -> bool {
    !PIPELINES_WITHOUT_CHECKOUT.contains(&template)
}

/// True while a run is actively executing, or finishing its step before it pauses.
fn executing(status: FlowStatus) -> bool {
    matches!(status, FlowStatus::Running | FlowStatus::Pausing)
}

/// True for a run that still wants the resource: not paused and not ended.
pub(super) fn wants_resource(status: FlowStatus) -> bool {
    !status.is_terminal() && !matches!(status, FlowStatus::Paused | FlowStatus::Pausing)
}

/// What a project run does with `key`: `(holds, waits for)`. A run that is neither executing nor
/// parked keeps holding until the daemon has restored the checkout, then the marker frees it.
pub(super) fn role_of(state: &FlowState, key: &str) -> (Option<String>, Option<String>) {
    let none = (None, None);
    if state.is_fresh() || state.effects_applied.contains(RELEASED_MARKER) {
        return none;
    }
    if parked_on_resource(state) {
        return if wants_resource(state.status) {
            (None, Some(key.to_string()))
        } else {
            none
        };
    }
    (Some(key.to_string()), None)
}

/// True when the daemon must give the checkout back now: the run ended or is paused. A run
/// waiting on an external event keeps the checkout.
pub(super) fn must_restore(state: &FlowState) -> bool {
    is_project_flow(state)
        && !state.is_fresh()
        && !state.effects_applied.contains(RELEASED_MARKER)
        && !parked_on_resource(state)
        && state.status != FlowStatus::WaitingExternal
        && (state.status.is_terminal() || !executing(state.status))
}

/// Why a `git.checkout` outcome leaves the main checkout off the branch of the ticket.
pub(super) fn checkout_failure(outcome: &ActionOutcome) -> Option<String> {
    match outcome {
        ActionOutcome::Ok(outputs) => {
            let blocked = outputs.get(OUTPUT_BLOCKED).and_then(Value::as_bool) == Some(true);
            blocked.then(|| {
                let message = outputs
                    .get(OUTPUT_MESSAGE)
                    .and_then(Value::as_str)
                    .unwrap_or(CHECKOUT_BLOCKED_DEFAULT);
                format!("{CHECKOUT_BLOCKED_PREFIX}{message}")
            })
        }
        ActionOutcome::TechnicalError(text) | ActionOutcome::BusinessError(text) => {
            Some(text.clone())
        }
        _ => Some(CHECKOUT_UNEXPECTED.to_string()),
    }
}

/// True when the current step of `state` is parked on a resource.
fn parked_on_resource(state: &FlowState) -> bool {
    state
        .current
        .as_ref()
        .and_then(|rid| state.steps.get(rid))
        .is_some_and(|step| {
            step.status == StepStatus::WaitingExternal
                && (step.waits_for_resource()
                    || step
                        .detail
                        .as_deref()
                        .is_some_and(|text| text.starts_with(resource::REASON_PREFIX)))
        })
}

/// True when a project run waits for the resource in an action step.
pub(super) fn waits_for_project(state: &FlowState) -> bool {
    is_project_flow(state) && parked_on_resource(state)
}

impl Executor {
    /// True while a project run holds, or waits for, the project's main checkout: it counts in the
    /// test lane. A run past its `git.restore` (waiting for the merge) no longer does.
    pub fn project_checkout_held(&self, state: &FlowState) -> bool {
        is_project_flow(state)
            && !state.status.is_terminal()
            && !state.effects_applied.contains(RELEASED_MARKER)
    }

    /// The directory a project flow works in: the test checkout of the project when one is set,
    /// else its main checkout.
    pub(super) fn project_checkout_path(&self, state: &FlowState) -> Option<PathBuf> {
        self.ports
            .sessions
            .test_checkout_for(&state.ticket)
            .or_else(|| {
                self.ports
                    .sessions
                    .project_for(&state.ticket)
                    .map(|project| project.path)
            })
    }

    /// The resource a project flow holds, `unity-editor:<project id>`.
    pub(super) fn project_resource(&self, state: &FlowState) -> Option<String> {
        let project = self.ports.sessions.project_for(&state.ticket)?;
        Some(aidp_unity::lock::resource_key(
            resource::UNITY_EDITOR,
            &project.id,
        ))
    }

    /// What a project flow does with its resource: `(holds, waits for)`.
    pub(super) fn project_role(&self, state: &FlowState) -> (Option<String>, Option<String>) {
        match self.project_resource(state) {
            Some(key) => role_of(state, &key),
            None => (None, None),
        }
    }

    /// True when `state` may give the checkout back: it holds the project's resource, or nobody
    /// does and the run ended. Never the checkout another run holds.
    fn holds_project_resource(&self, state: &FlowState) -> bool {
        let holder = self
            .project_resource(state)
            .and_then(|resource| self.resources.snapshot(&resource).0);
        match holder {
            Some(holder) => holder.flow_key == state.key,
            None => state.status.is_terminal(),
        }
    }

    /// Drops the front of the queue of `resource` while it no longer waits for it (run ended,
    /// paused, moved on, or unreadable), so one dead waiter never blocks the others.
    pub(super) fn prune_stale_waiters(self: &Arc<Self>, resource: &str) {
        loop {
            let Some(front) = self.resources.snapshot(resource).1.into_iter().next() else {
                return;
            };
            let waits = self
                .load(&front)
                .is_ok_and(|(_, state)| self.resource_role(&state).1.as_deref() == Some(resource));
            if waits {
                return;
            }
            let changes = self.resources.sync(&front, None, None);
            if changes.is_empty() {
                return;
            }
            self.announce(changes);
        }
    }

    /// True when `key` could take `resource` now, once stale waiters are out of the way.
    pub(super) fn grant_ready(self: &Arc<Self>, resource: &str, key: &str) -> bool {
        self.prune_stale_waiters(resource);
        self.resources.can_grant(resource, key)
    }

    /// Before an action runs: `git.checkout` and `git.push` of a project flow take the resource.
    /// `Some(outcome)` ends the job with it (resource busy, or the checkout could not be redone).
    pub(super) fn project_gate(self: &Arc<Self>, job: &ActionJob) -> Option<ActionOutcome> {
        if job.effect_id.starts_with(MANUAL_PREFIX) || !needs_checkout(&job.name) {
            return None;
        }
        let state = match self.load(&job.key) {
            Ok((_, state)) => state,
            Err(error) => {
                tracing::warn!(key = %job.key, %error, "project checkout action refused: run state unreadable");
                return Some(ActionOutcome::TechnicalError(STATE_UNREADABLE.to_string()));
            }
        };
        if !is_project_flow(&state) {
            return None;
        }
        let Some(resource_key) = self.project_resource(&state) else {
            return Some(ActionOutcome::TechnicalError(
                "no project matches the ticket, the project checkout is not locked".to_string(),
            ));
        };
        let (answer, change) = self
            .resources
            .acquire(&resource_key, self.resource_holder(&state));
        self.announce(change.into_iter().collect());
        if answer == Acquire::Busy {
            return Some(ActionOutcome::WaitingExternal {
                reason: format!("{}{}", resource::REASON_PREFIX, resource::UNITY_EDITOR),
                outputs: BTreeMap::new(),
            });
        }
        if is_checkout_action(&job.name) {
            return self
                .release_pr_branch(&state)
                .map(ActionOutcome::BusinessError);
        }
        self.reenter_project_checkout(&job.repo, &state)
    }

    /// Frees the ticket branch from the PR worktree that holds it, else git refuses the checkout.
    /// `Some(reason)` when that worktree still carries work that is not pushed.
    fn release_pr_branch(&self, state: &FlowState) -> Option<String> {
        let project = self.ports.sessions.project_for(&state.ticket)?;
        let key = super::pipeline_inputs::ticket_key(state);
        let branches = TICKET_BRANCH_PREFIXES.map(|prefix| format!("{prefix}{key}"));
        aidp_gateway_sessions::worktrees::release_pr_worktree(
            &*self.ports.runner,
            &project.path,
            self.store.vault_root(),
            &aidp_core::vault::repo_segment(&project.path),
            &branches,
            &|path| self.ports.sessions.workspace_holder(path),
        )
        .err()
    }

    /// A run retried after the daemon gave its checkout back checks its branch out again.
    /// `Some(outcome)` when that failed. The caller must not hold the key lock of the run.
    pub(super) fn reenter_project_checkout(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
    ) -> Option<ActionOutcome> {
        if !state.effects_applied.contains(RELEASED_MARKER) {
            return None;
        }
        if let Some(reason) = self.release_pr_branch(state) {
            return Some(ActionOutcome::BusinessError(reason));
        }
        let outcome = self.run_registered(state, ACTION_GIT_CHECKOUT);
        if let Some(reason) = checkout_failure(&outcome) {
            return Some(ActionOutcome::BusinessError(reason));
        }
        self.set_released(repo, &state.key, CheckoutState::Held);
        None
    }

    /// Before a pipeline starts in a project flow, puts the main checkout on the branch of the
    /// ticket: `git.checkout` does nothing on the right branch, else it switches. `Some(reason)`
    /// when that failed: the pipeline must not start. The caller holds the key lock and the resource.
    pub(super) fn ensure_project_checkout(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        template: &str,
    ) -> Option<String> {
        if !is_project_flow(state) || !needs_main_checkout(template) {
            return None;
        }
        if let Some(reason) = self.release_pr_branch(state) {
            return Some(reason);
        }
        let outcome = self.run_registered(state, ACTION_GIT_CHECKOUT);
        let failure = checkout_failure(&outcome);
        if failure.is_none() && state.effects_applied.contains(RELEASED_MARKER) {
            self.write_released(repo, &state.key, CheckoutState::Held);
        }
        failure
    }

    fn run_registered(&self, state: &FlowState, name: &str) -> ActionOutcome {
        let Some(action) = self.registry.action(name) else {
            return ActionOutcome::TechnicalError(format!("unknown action `{name}`"));
        };
        let workspace = self.project_checkout_path(state);
        let context = ActionContext {
            key: state.key.as_str(),
            workspace: workspace.as_deref(),
            runner: &self.action_processes,
        };
        action.run(&context, &BTreeMap::new())
    }

    /// Sets or clears the marker that tells the checkout was given back.
    /// Under the key lock: a transition of the run saves its state from a copy loaded earlier.
    pub(super) fn set_released(&self, repo: &str, key: &str, checkout: CheckoutState) {
        let guard = self.key_lock(key);
        let _held = lock(&guard);
        self.write_released(repo, key, checkout);
    }

    /// [`Self::set_released`] for a caller that already holds the key lock.
    fn write_released(&self, repo: &str, key: &str, checkout: CheckoutState) {
        let Ok((_, mut state)) = self.load(key) else {
            return;
        };
        let changed = match checkout {
            CheckoutState::Released => state.effects_applied.insert(RELEASED_MARKER.to_string()),
            CheckoutState::Held => state.effects_applied.remove(RELEASED_MARKER),
        };
        if changed {
            if let Err(error) = self.store.save_state(repo, &state, &self.now()) {
                tracing::warn!(key, %error, "project checkout marker not saved");
            }
        }
    }

    /// After a job: `git.checkout` done clears the marker, `git.restore` done (or the restore of a
    /// run's end, whatever its outcome) sets it and frees the resource.
    pub(super) fn project_job_done(self: &Arc<Self>, job: &ActionJob, outcome: &ActionOutcome) {
        let ok = matches!(outcome, ActionOutcome::Ok(_));
        if is_checkout_action(&job.name) && ok {
            self.set_released(&job.repo, &job.key, CheckoutState::Held);
        }
        let ended = job.effect_id == END_RESTORE_EFFECT;
        if is_restore_action(&job.name) && ended && !ok {
            // The checkout may still be dirty: keep it held (no release), say so once, retry later.
            let first = lock(&self.restore_failed).insert(job.key.clone());
            tracing::warn!(key = %job.key, "end-of-run git.restore failed: test checkout may be dirty, retrying");
            if first {
                self.journal(
                    &job.key,
                    None,
                    "end-of-run git.restore failed: the test checkout may be left dirty; retried on every dispatcher tick, no new test flow starts before it succeeds".to_string(),
                );
            }
            return;
        }
        if is_restore_action(&job.name) && (ok || ended) {
            lock(&self.restore_failed).remove(&job.key);
            self.set_released(&job.repo, &job.key, CheckoutState::Released);
            if let Ok((_, state)) = self.load(&job.key) {
                self.sync_resources(&state);
            }
        }
    }

    /// Keys of the ended project runs whose checkout restore is still to be redone.
    pub fn failed_restores(&self) -> Vec<String> {
        lock(&self.restore_failed).iter().cloned().collect()
    }

    /// Redoes, once, the end-of-run restore of every project run whose restore failed.
    pub fn retry_failed_restores(self: &Arc<Self>) {
        for key in self.failed_restores() {
            let Ok((repo, state)) = self.load(&key) else {
                lock(&self.restore_failed).remove(&key);
                continue;
            };
            if state.effects_applied.contains(RELEASED_MARKER) {
                lock(&self.restore_failed).remove(&key);
                continue;
            }
            self.spawn_action(ActionJob {
                key,
                repo,
                effect_id: END_RESTORE_EFFECT.to_string(),
                name: ACTION_GIT_RESTORE.to_string(),
                with: BTreeMap::new(),
            });
        }
    }

    /// A project run that ended, paused or waits gives its checkout back, whatever the way.
    pub(super) fn end_project_checkout(self: &Arc<Self>, repo: &str, state: &FlowState) {
        if !must_restore(state) || !self.holds_project_resource(state) {
            return;
        }
        self.spawn_action(ActionJob {
            key: state.key.clone(),
            repo: repo.to_string(),
            effect_id: END_RESTORE_EFFECT.to_string(),
            name: ACTION_GIT_RESTORE.to_string(),
            with: BTreeMap::new(),
        });
    }
}

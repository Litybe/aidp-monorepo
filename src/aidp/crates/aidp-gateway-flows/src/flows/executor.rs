//! Effect loop: run what `advance` says, feed the result back.
//! State is written before the effect; an applied id is never replayed.

use super::action_processes::FlowActionProcesses;
use super::events;
use super::facts;
use super::lock::{workspace_key, WorkspaceGuard};
use super::map_flow_error;
use super::pipeline_inputs;
use super::recovery::FlowWorker;
use super::registry::{
    ActionContext, PipelineLaunch, ProbeContext, Registry, SessionStart, SessionState,
    DEFAULT_AUTONOMOUS, WITH_AUTONOMOUS, WITH_AUTO_APPROVE_GATES, WITH_ENGINE,
};
use super::store::{FlowStore, InboxItem, JournalLine, Runtime, WaitRecord};
use super::FlowEngineError;
use crate::models::action_job::ID_SEPARATOR;
use crate::models::constants::flow_actions::{
    ACTION_GH_MERGE, EVENT_FLOW_MERGED, OUTPUT_CONFLICT, OUTPUT_MERGED, WITH_IGNORE_CHECKS,
};
use crate::models::constants::flow_facts::{FACT_SHA, LIVE_STATUS_TIMEOUT};
use crate::models::constants::flow_inbox_context::{CONTEXT_FROM_STEP, CONTEXT_OUTPUT_KEYS};
use crate::models::constants::flow_manual::WORKSPACE_BUSY;
use crate::models::constants::flow_probes::OUTPUT_PASSED;
use crate::models::constants::pr_status_keys::KEY_STATE;
use crate::models::constants::ticket_flow::{STEP_CHECKS, STEP_MERGE, STEP_READY};
use crate::models::constants::ticket_force::EVENT_TICKET_STATUS;
use crate::models::enums::agent_executor::AgentExecutor;
use crate::models::enums::engine::Engine;
use crate::models::enums::FlowTicketReason;
use crate::models::pr_workspace_holder::PrWorkspaceHolder;
use crate::models::ticket_status_event::TicketStatusEvent;
use crate::models::PendingAgentQuestion;
pub use crate::models::Ports;
use crate::models::{ActionJob, ExternalManualEntry, IndexEntry};
use crate::pr_workspace_holder;
use crate::sync::lock;
use crate::threads;
use crate::time::now_iso_with;
use crate::unity_lock::{self, Acquire, Change, ResourceHolder, ResourceManager};
use aidp_flows::models::constants::resource;
pub use aidp_flows::step_at_cursor;
use aidp_flows::{
    effect_id, ActionOutcome, Effect, EffectKind, EffectName, Event, FlowMachine, FlowState,
    FlowStatus, HumanDecision, PipelineRunStatus, Step, StepKind, StepReason, StepStatus,
    MANUAL_PREFIX,
};
use aidp_fsm::Machine;
use aidp_tickets::ledger;
use aidp_tickets::model::{guard, Actor, Status};
use aidp_tickets::models::enums::pr_state::PrState;
use aidp_tickets::store::TicketStore;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[path = "project_checkout.rs"]
mod project_checkout;

const LOCK_POLL: Duration = Duration::from_millis(25);
const LOCK_POLL_MAX: Duration = Duration::from_millis(200);
const FLOWS_ACTION_LOOP: &str = "flows-action";
const PANIC_MESSAGE: &str = "action panicked";
const UNKNOWN_ACTION_PREFIX: &str = "unknown action";
/// Bus event published when a ticket reaches its token or Pixellab ceiling.
pub const TICKET_BUDGET_EVENT: &str = "ticket.budget_exceeded";
const NO_PROJECT_MESSAGE: &str = "no project matches the ticket";

pub struct Executor {
    pub(super) store: FlowStore,
    registry: Registry,
    pub(super) ports: Ports,
    key_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    inflight: Mutex<HashSet<String>>,
    stopping: AtomicBool,
    transitions: RwLock<()>,
    action_admission: Mutex<()>,
    action_workers: Mutex<Vec<JoinHandle<()>>>,
    action_processes: FlowActionProcesses,
    resources: ResourceManager,
    /// Ended project runs whose `git.restore` failed: the checkout may be dirty, it is restored
    /// again on every dispatcher tick and counts in the test lane until that works.
    pub(super) restore_failed: Mutex<HashSet<String>>,
    /// Last reason a non-manual pipeline step could not start, per run: journaled once per change.
    start_waits: Mutex<HashMap<String, String>>,
    /// Runs being aborted: no pipeline starts for them while the abort waits for the key lock.
    aborting: Mutex<HashSet<String>>,
}

/// MCP server of the Unity editor, denied to the pipeline steps of worktree flows.
const UNITY_MCP_ALL_TOOLS: &str = "*";

/// True for the effects that need no later step: a journal line and a bus event.
fn is_light(effect: &Effect) -> bool {
    matches!(
        effect.kind,
        EffectKind::Journal { .. } | EffectKind::Emit { .. }
    )
}

/// Marks the light effects of a transition applied in `state` and returns its journal lines, so
/// the state, its marks and its lines reach the database in one transaction.
fn settle_light_effects(state: &mut FlowState, effects: &[Effect]) -> Vec<JournalLine> {
    let mut lines = Vec::new();
    for effect in effects.iter().filter(|effect| is_light(effect)) {
        if !state.effects_applied.insert(effect.id.clone()) {
            continue;
        }
        if let EffectKind::Journal { at, line } = &effect.kind {
            lines.push(JournalLine {
                at: at.clone(),
                line: line.clone(),
                actor: None,
                id: Some(effect.id.clone()),
            });
        }
    }
    lines
}

/// Escapes every non-ASCII character as `\uXXXX`, so the file survives any shell or code page.
pub fn ascii_json(value: &Value) -> String {
    let text = serde_json::to_string_pretty(value).unwrap_or_default();
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii() {
            escaped.push(character);
            continue;
        }
        let mut units = [0u16; 2];
        for unit in character.encode_utf16(&mut units) {
            let _ = write!(escaped, "\\u{unit:04x}");
        }
    }
    escaped
}

fn file_safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// True when `id` names a step of `steps` or of any step nested in a body.
fn def_has_step(steps: &[aidp_flows::Step], id: &str) -> bool {
    steps
        .iter()
        .any(|step| step.id == id || def_has_step(&step.body, id))
}

/// The ticket status a delivery run implies, or `None` once the run is aborted.
pub(crate) fn ticket_status_of(state: &FlowState) -> Option<Status> {
    let step_done = |id: &str| {
        state
            .steps
            .get(id)
            .is_some_and(|step| step.status == StepStatus::Done)
    };
    let merged = state.steps.get(STEP_MERGE).is_some_and(|step| {
        step.status == StepStatus::Done
            && step.outputs.get(OUTPUT_CONFLICT).and_then(Value::as_bool) != Some(true)
            && step.outputs.get(OUTPUT_MERGED).and_then(Value::as_bool) != Some(false)
    });
    let checks_defined = state.steps.contains_key(STEP_CHECKS)
        || def_has_step(&state.def.steps, STEP_CHECKS)
        || state
            .def
            .blocks
            .values()
            .any(|steps| def_has_step(steps, STEP_CHECKS));
    let checks_passed = state.steps.get(STEP_CHECKS).is_some_and(|step| {
        step.status == StepStatus::Done
            && step.outputs.get(OUTPUT_PASSED).and_then(Value::as_bool) == Some(true)
    });
    match state.status {
        FlowStatus::Aborted => None,
        _ if merged => Some(Status::Done),
        FlowStatus::Escalated | FlowStatus::Failed => Some(Status::Blocked),
        _ if step_done(STEP_READY) && (!checks_defined || checks_passed) => Some(Status::InReview),
        _ => Some(Status::InProgress),
    }
}

/// The step the machine is positioned on: the top frame's step at its index.
fn gates_of(with: &BTreeMap<String, Value>) -> Option<Vec<String>> {
    let list = with.get(WITH_AUTO_APPROVE_GATES)?.as_array()?;
    Some(
        list.iter()
            .filter_map(|gate| gate.as_str().map(str::to_string))
            .collect(),
    )
}

impl Executor {
    pub fn new(store: FlowStore, registry: Registry, ports: Ports) -> Arc<Self> {
        Arc::new(Executor {
            action_processes: FlowActionProcesses::new(ports.runner.clone()),
            store,
            registry,
            ports,
            key_locks: Mutex::new(HashMap::new()),
            inflight: Mutex::new(HashSet::new()),
            stopping: AtomicBool::new(false),
            transitions: RwLock::new(()),
            action_admission: Mutex::new(()),
            action_workers: Mutex::new(Vec::new()),
            resources: ResourceManager::default(),
            restore_failed: Mutex::new(HashSet::new()),
            start_waits: Mutex::new(HashMap::new()),
            aborting: Mutex::new(HashSet::new()),
        })
    }

    pub(super) fn require_running(&self) -> anyhow::Result<()> {
        if self.stopping.load(Ordering::SeqCst) {
            return Err(aidp_core::DomainError::ShuttingDown.into());
        }
        Ok(())
    }

    pub(super) fn transition(&self) -> anyhow::Result<RwLockReadGuard<'_, ()>> {
        self.require_running()?;
        let guard = self
            .transitions
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.require_running()?;
        Ok(guard)
    }

    pub(super) fn shutdown(&self) -> anyhow::Result<()> {
        self.stopping.store(true, Ordering::SeqCst);
        {
            let _transitions = self
                .transitions
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let _admission = lock(&self.action_admission);
            self.store.freeze();
        }
        self.action_processes.shutdown()?;
        let workers = std::mem::take(&mut *lock(&self.action_workers));
        let mut join_failed = false;
        for worker in workers {
            join_failed |= worker.join().is_err();
        }
        anyhow::ensure!(
            !join_failed,
            crate::models::constants::flow_shutdown::JOIN_FAILED
        );
        self.action_processes.shutdown()
    }

    /// True when no action is in flight and no run is being transitioned.
    pub fn is_idle(&self) -> bool {
        if !lock(&self.inflight).is_empty() {
            return false;
        }
        lock(&self.key_locks)
            .values()
            .all(|guard| !matches!(guard.try_lock(), Err(std::sync::TryLockError::WouldBlock)))
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// The ports the executor reaches the outside world through.
    pub fn ports(&self) -> &Ports {
        &self.ports
    }

    /// The persisted runs, read without taking any run lock.
    pub fn store(&self) -> &FlowStore {
        &self.store
    }

    /// True while an action of run `key` is being executed by a worker thread.
    pub fn has_inflight_action(&self, key: &str) -> bool {
        let prefix = format!("{key}{ID_SEPARATOR}");
        lock(&self.inflight)
            .iter()
            .any(|id| id.starts_with(&prefix))
    }

    pub fn now(&self) -> String {
        self.ports.clock.now_rfc3339()
    }

    pub(super) fn key_lock(&self, key: &str) -> Arc<Mutex<()>> {
        lock(&self.key_locks)
            .entry(key.to_string())
            .or_default()
            .clone()
    }

    /// The repo segment and state of run `key`.
    pub fn load(&self, key: &str) -> anyhow::Result<(String, FlowState)> {
        let not_found = || FlowEngineError::NotFound(format!("no flow run for `{key}`"));
        let repo = self.store.index_get(key).ok_or_else(not_found)?.repo;
        let state = self.store.read_state(key)?.ok_or_else(not_found)?;
        Ok((repo, state))
    }

    /// Saves a run that has not started yet and starts it, under the run's lock.
    pub fn start_run(
        self: &Arc<Self>,
        repo: &str,
        state: FlowState,
        ticket: Value,
        entry: Option<String>,
    ) -> anyhow::Result<FlowState> {
        let _transition = self.transition()?;
        let key = state.key.clone();
        let guard = self.key_lock(&key);
        let _held = lock(&guard);
        self.store.save_state(repo, &state, &self.now())?;
        self.deliver_locked(
            &key,
            Event::Start {
                ticket,
                at: self.now(),
                entry,
            },
        )
    }

    /// Applies `event` to run `key` and performs the resulting effects.
    pub fn deliver(self: &Arc<Self>, key: &str, event: Event) -> anyhow::Result<FlowState> {
        let _transition = self.transition()?;
        let guard = self.key_lock(key);
        let _held = lock(&guard);
        self.deliver_locked(key, event)
    }

    /// Like [`Self::deliver`] for results coming back from workers: a stale
    /// or refused result is dropped, not reported.
    fn deliver_quiet(self: &Arc<Self>, key: &str, event: Event) {
        if let Err(error) = self.deliver(key, event) {
            tracing::debug!(key, %error, "flow event dropped");
        }
    }

    /// A conflict when the detail of the final flow `key` was purged: it can no longer be replayed or advanced.
    pub(super) fn refuse_purged(&self, key: &str) -> anyhow::Result<()> {
        if self.store.detail_purged(key) {
            return Err(FlowEngineError::Conflict {
                message: format!("the detail of flow `{key}` was purged: start a new run"),
                existing: None,
            }
            .into());
        }
        Ok(())
    }

    pub(super) fn deliver_locked(
        self: &Arc<Self>,
        key: &str,
        event: Event,
    ) -> anyhow::Result<FlowState> {
        self.refuse_purged(key)?;
        let (repo, state) = self.load(key)?;
        self.raise_ceiling_on_approval(&state, &event)?;
        let (mut next, effects) = FlowMachine::advance(state, event).map_err(map_flow_error)?;
        let lines = settle_light_effects(&mut next, &effects);
        self.store
            .save_state_with_journal(&repo, &next, &self.now(), &lines)?;
        self.sync_ticket_status(&next);
        self.sync_resources(&next);
        self.end_project_checkout(&repo, &next);
        if next.status.is_terminal() {
            lock(&self.start_waits).remove(key);
        }
        self.apply_effects(&repo, key, effects)?;
        self.load(key).map(|(_, state)| state)
    }

    /// Moves the local ticket of any run to the status the run implies, as the flow actor.
    /// A missing note or an illegal edge leaves the ticket as it is.
    fn sync_ticket_status(&self, state: &FlowState) {
        let Some(target) = ticket_status_of(state) else {
            return;
        };
        let vault = self.store.vault_root();
        if !vault.is_dir() {
            return;
        }
        if let Err(error) = self.write_ticket_status(vault, state, target) {
            tracing::debug!(key = %state.key, %error, "ticket status left unchanged");
        }
    }

    fn write_ticket_status(
        &self,
        vault: &std::path::Path,
        state: &FlowState,
        target: Status,
    ) -> anyhow::Result<()> {
        let tickets = TicketStore::open(vault)?;
        let ticket_key = pipeline_inputs::ticket_key(state);
        let from = tickets.update(ticket_key, |ticket, _, _| {
            let from = ticket.status;
            let flow_changed = ticket.autopilot.flow.as_deref() != Some(state.def.id.as_str());
            if from == target && !flow_changed {
                return Ok(None);
            }
            let moves = from != target;
            if moves {
                guard(from, target, Actor::Flow, false)?;
                ticket.status = target;
            }
            if target == Status::Blocked {
                let refused = state.steps.values().any(|step| {
                    step.status == StepStatus::Escalated
                        && step.reason.as_deref() == Some(StepReason::TicketBudget.as_str())
                });
                let reason = if refused {
                    FlowTicketReason::Budget
                } else if state.status == FlowStatus::Failed {
                    FlowTicketReason::Failed
                } else {
                    FlowTicketReason::Escalated
                };
                ticket.autopilot.blocked_reason = Some(reason.as_str().to_string());
            }
            ticket.autopilot.flow = Some(state.def.id.clone());
            Ok(Some((from, moves)))
        })?;
        if let Some((from, true)) = from {
            ledger::append(
                vault,
                &ledger::Event {
                    ts: chrono::Utc::now(),
                    key: ticket_key.to_string(),
                    from: Some(from),
                    to: target,
                    actor: Actor::Flow,
                    reason: Some(FlowTicketReason::StatusSync.as_str().to_string()),
                    session_id: None,
                },
            );
            self.ports.bus.emit(
                EVENT_TICKET_STATUS,
                serde_json::to_value(TicketStatusEvent {
                    key: ticket_key,
                    status: target.as_str(),
                })?,
            );
        }
        Ok(())
    }

    fn apply_effects(
        self: &Arc<Self>,
        repo: &str,
        key: &str,
        effects: Vec<Effect>,
    ) -> anyhow::Result<()> {
        for effect in effects {
            let state = self.load(key)?.1;
            let light = is_light(&effect);
            if !light && state.effects_applied.contains(&effect.id) {
                continue;
            }
            match self.apply_effect(repo, &state, &effect) {
                Ok(()) if !light => self.mark_applied(repo, key, &[effect.id])?,
                Ok(()) => {}
                Err(error) => {
                    tracing::warn!(key, effect = %effect.id, %error, "flow effect failed");
                }
            }
        }
        Ok(())
    }

    fn mark_applied(&self, repo: &str, key: &str, ids: &[String]) -> anyhow::Result<()> {
        let (_, mut state) = self.load(key)?;
        state.effects_applied.extend(ids.iter().cloned());
        self.store.save_state(repo, &state, &self.now())
    }

    fn apply_effect(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        effect: &Effect,
    ) -> anyhow::Result<()> {
        let key = state.key.as_str();
        match &effect.kind {
            EffectKind::Journal { .. } => {}
            EffectKind::Emit {
                event,
                step,
                detail,
            } => {
                events::publish(
                    &self.ports.bus,
                    *event,
                    state,
                    step.as_deref(),
                    detail.as_deref(),
                );
            }
            EffectKind::RunAction { step, name, with } => {
                if step.starts_with(MANUAL_PREFIX) && self.external_action(repo, key, name) {
                    let entry = ExternalManualEntry {
                        step: step.clone(),
                        name: name.clone(),
                        with: with.clone(),
                        created_at: self.now(),
                    };
                    self.hold_manual(repo, key, &effect.id, entry)?;
                } else {
                    self.spawn_action(ActionJob {
                        key: key.to_string(),
                        repo: repo.to_string(),
                        effect_id: effect.id.clone(),
                        name: name.clone(),
                        with: with.clone(),
                    });
                }
            }
            EffectKind::StartPipeline {
                step,
                template,
                with,
                effort,
            } => self.start_pipeline(
                repo,
                state,
                &effect.id,
                step,
                template,
                with,
                effort.as_deref(),
            )?,
            EffectKind::CancelSession { step } => self.cancel_session(repo, state, step)?,
            EffectKind::CreateInboxEntry {
                step,
                prompt,
                choices,
            } => self.create_inbox(repo, state, step, prompt.clone(), choices.clone())?,
            EffectKind::ResolveInboxEntry { step } => self.resolve_inbox(repo, key, step)?,
            EffectKind::StartWait { step, probe, with } => {
                self.start_wait(repo, state, &effect.id, step, probe, with)?
            }
        }
        Ok(())
    }

    /// Adds a line to the run's journal, attributed to `actor` when given.
    pub fn journal(&self, key: &str, actor: Option<&str>, line: String) {
        if self.stopping.load(Ordering::SeqCst) {
            return;
        }
        let Ok((repo, _)) = self.load(key) else {
            return;
        };
        self.store.append_journal(
            &repo,
            key,
            &JournalLine {
                at: self.now(),
                line,
                actor: actor.map(str::to_string),
                id: None,
            },
        );
    }

    fn spawn_action(self: &Arc<Self>, job: ActionJob) {
        if self.external_action(&job.repo, &job.key, &job.name) {
            return;
        }
        let _admission = lock(&self.action_admission);
        if self.stopping.load(Ordering::SeqCst) {
            return;
        }
        if !lock(&self.inflight).insert(job.inflight_id()) {
            return;
        }
        let executor = self.clone();
        let worker = std::thread::spawn(move || {
            threads::guarded(FlowWorker::Action.as_str(), || executor.run_job(&job));
            lock(&executor.inflight).remove(&job.inflight_id());
        });
        let mut workers = lock(&self.action_workers);
        let mut running = Vec::new();
        for completed in workers.drain(..) {
            if completed.is_finished() {
                let _ = completed.join();
            } else {
                running.push(completed);
            }
        }
        running.push(worker);
        *workers = running;
    }

    fn run_job(self: &Arc<Self>, job: &ActionJob) {
        let outcome = match self.project_gate(job) {
            Some(held) => held,
            None => {
                let Some(outcome) = self.execute_action(job) else {
                    return;
                };
                self.project_job_done(job, &outcome);
                outcome
            }
        };
        let merged = matches!(&outcome, ActionOutcome::Ok(outputs)
            if outputs.get(OUTPUT_MERGED).and_then(Value::as_bool) == Some(true));
        if job.name == crate::models::constants::flow_actions::ACTION_GH_MERGE && merged {
            self.ports.bus.emit(
                EVENT_FLOW_MERGED,
                serde_json::json!({ "key": job.key, "repo": job.repo }),
            );
        }
        self.deliver_quiet(
            &job.key,
            Event::ActionFinished {
                effect_id: job.effect_id.clone(),
                outcome,
                at: self.now(),
            },
        );
    }

    /// True when the live status of the run's pull request is merged: a human merged it by hand.
    pub(super) fn pr_already_merged(&self, key: &str) -> bool {
        facts::refresh_within(self.registry.pr_status_source(), key, LIVE_STATUS_TIMEOUT)
            .is_some_and(|status| status_is_merged(&status))
    }

    /// Fails a `gh.merge` of an automated step when the run holds no approved human step.
    /// A merge asked by hand (manual effect) is a human act and is not held back.
    fn merge_refusal(&self, job: &ActionJob) -> Option<ActionOutcome> {
        let is_merge = job.name == crate::models::constants::flow_actions::ACTION_GH_MERGE;
        if !is_merge || job.effect_id.starts_with(MANUAL_PREFIX) {
            return None;
        }
        let approved = self
            .load(&job.key)
            .is_ok_and(|(_, state)| aidp_flows::approval::merge_is_authorized(&state));
        (!approved && !self.pr_already_merged(&job.key)).then(|| {
            ActionOutcome::BusinessError(
                crate::models::constants::flow_actions::MERGE_NOT_APPROVED_MESSAGE.to_string(),
            )
        })
    }

    /// The commit a `gh.merge` of an automated step is pinned to when only the approvals policy
    /// authorizes it: the one the policy read, so a branch that moved since is refused.
    fn policy_merge_pin(&self, job: &ActionJob) -> Option<String> {
        let is_merge = job.name == crate::models::constants::flow_actions::ACTION_GH_MERGE;
        if !is_merge || job.effect_id.starts_with(MANUAL_PREFIX) {
            return None;
        }
        let (_, state) = self.load(&job.key).ok()?;
        aidp_flows::approval::policy_merge_pin(&state)
    }

    /// True for a `gh.merge` a human asked by hand or approved: failing checks do not stop it.
    fn merge_ignores_checks(&self, job: &ActionJob) -> bool {
        if job.name != ACTION_GH_MERGE {
            return false;
        }
        job.effect_id.starts_with(MANUAL_PREFIX)
            || self
                .load(&job.key)
                .is_ok_and(|(_, state)| aidp_flows::approval::holds_human_approval(&state))
    }

    /// Runs the action. `None` means the workspace stayed busy: the step
    /// stays running and the next reconcile launches the action again.
    fn execute_action(&self, job: &ActionJob) -> Option<ActionOutcome> {
        if self.stopping.load(Ordering::SeqCst) {
            return None;
        }
        let Some(action) = self.registry.action(&job.name) else {
            return Some(ActionOutcome::TechnicalError(format!(
                "{UNKNOWN_ACTION_PREFIX} `{}`",
                job.name
            )));
        };
        if let Some(refused) = self.merge_refusal(job) {
            return Some(refused);
        }
        let vault = self.store.vault_root();
        let workspace_id = workspace_key(vault, &job.repo, &job.key);
        let _guard = if action.writes() {
            Some(self.acquire(&workspace_id, job)?)
        } else {
            None
        };
        let project_dir = self
            .load(&job.key)
            .ok()
            .map(|(_, state)| state)
            .filter(project_checkout::is_project_flow)
            .and_then(|state| self.project_checkout_path(&state));
        let workspace = project_dir
            .unwrap_or_else(|| crate::worktrees::worktree_path(vault, &job.repo, &job.key));
        let action_key = job.key.as_str();
        let context = ActionContext {
            key: action_key,
            workspace: workspace.is_dir().then_some(workspace.as_path()),
            runner: &self.action_processes,
        };
        let outcome = crate::threads::guarded(FLOWS_ACTION_LOOP, || {
            let with = self.with_facts(job, action.placeholders(), true);
            action.run(&context, &with)
        });
        Some(outcome.unwrap_or_else(|| ActionOutcome::TechnicalError(PANIC_MESSAGE.to_string())))
    }

    /// The job's `with`, completed with the run's facts for every placeholder it leaves out.
    /// `live` allows the one `gh` read behind `sha`; the external listing never makes it.
    pub(super) fn with_facts(
        &self,
        job: &ActionJob,
        placeholders: Vec<String>,
        live: bool,
    ) -> BTreeMap<String, Value> {
        let mut with = job.with.clone();
        if let Some(pinned) = self.policy_merge_pin(job) {
            with.insert(FACT_SHA.to_string(), Value::String(pinned));
        }
        if self.merge_ignores_checks(job) {
            with.insert(WITH_IGNORE_CHECKS.to_string(), Value::Bool(true));
        } else {
            with.remove(WITH_IGNORE_CHECKS);
        }
        let missing: Vec<String> = placeholders
            .into_iter()
            .filter(|name| !with.contains_key(name))
            .collect();
        if missing.is_empty() {
            return with;
        }
        let Ok((_, state)) = self.load(&job.key) else {
            return with;
        };
        let source = self.registry.pr_status_source();
        let status = || {
            live.then(|| facts::status_within(source, &job.key, LIVE_STATUS_TIMEOUT))
                .flatten()
        };
        for (name, value) in facts::collect(&state, &missing, status) {
            with.entry(name).or_insert(value);
        }
        with
    }

    fn acquire(&self, workspace_id: &str, job: &ActionJob) -> Option<WorkspaceGuard> {
        let deadline = Instant::now() + self.ports.lock_wait;
        let mut poll = LOCK_POLL;
        loop {
            if self.stopping.load(Ordering::SeqCst) {
                return None;
            }
            if let Some(guard) =
                WorkspaceGuard::acquire_for_stage(&self.ports.lock, workspace_id, &job.name)
            {
                return Some(self.record_holder(guard, job));
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return None;
            }
            std::thread::sleep(poll.min(remaining));
            poll = (poll * 2).min(LOCK_POLL_MAX);
        }
    }

    /// Records the action as holder of the PR branch in the vault, removed when the guard drops.
    fn record_holder(&self, guard: WorkspaceGuard, job: &ActionJob) -> WorkspaceGuard {
        let Some(number) = pr_workspace_holder::pr_number_of(&job.with) else {
            return guard;
        };
        let vault = self.store.vault_root().to_path_buf();
        let holder = PrWorkspaceHolder {
            stage: job.name.clone(),
            run_id: None,
            session_id: None,
            acquired_at: now_iso_with(self.ports.clock.as_ref()),
        };
        if let Err(error) = pr_workspace_holder::write(&vault, &job.repo, number, &holder) {
            tracing::warn!(%error, number, "workspace holder not recorded");
            return guard;
        }
        let repo = job.repo.clone();
        guard.on_release(move || pr_workspace_holder::release(&vault, &repo, number, &holder))
    }

    #[allow(clippy::too_many_arguments)]
    fn start_pipeline(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        effect: &str,
        step: &str,
        template: &str,
        with: &BTreeMap<String, Value>,
        effort: Option<&str>,
    ) -> anyhow::Result<()> {
        let key = state.key.as_str();
        if lock(&self.aborting).contains(key) {
            return Ok(());
        }
        let policy = self
            .store
            .read_runtime(repo, key)?
            .start_request
            .and_then(|request| request.policy);
        if !self.ports.budget.allows(template) {
            if step.starts_with(MANUAL_PREFIX) {
                self.journal(
                    key,
                    None,
                    format!("{step} not started: {}", StepReason::Budget.as_str()),
                );
            } else {
                self.deliver_locked(
                    key,
                    Event::BudgetInsufficient {
                        step: step.to_string(),
                        at: self.now(),
                    },
                )?;
            }
            return Ok(());
        }
        if !step.starts_with(MANUAL_PREFIX) && self.hold_for_ticket_ceiling(key, state, step)? {
            return Ok(());
        }
        let Some(project) = self.ports.sessions.project_for(&state.ticket) else {
            return self.pipeline_start_failed(key, effect, NO_PROJECT_MESSAGE.to_string());
        };
        if let Some(name) = self.wait_for_resource(state, step) {
            return self
                .deliver_locked(
                    key,
                    Event::ResourceBusy {
                        step: step.to_string(),
                        resource: name,
                        at: self.now(),
                    },
                )
                .map(|_| ());
        }
        if !step.starts_with(MANUAL_PREFIX) {
            if let Some(reason) = self.ensure_project_checkout(repo, state, template) {
                return self.pipeline_start_failed(key, effect, reason);
            }
        }
        let iteration = state.steps.get(step).map_or(0, |s| s.iteration);
        if self.resume_previous_run(repo, key, effect, step, iteration)? {
            return Ok(());
        }
        let inputs_file = self.write_inputs(repo, state, step, iteration, with)?;
        let launch = PipelineLaunch {
            key: key.to_string(),
            ticket_key: pipeline_inputs::ticket_key(state).to_string(),
            provider: None,
            permission_mode: None,
            strict_mcp_config: None,
            mcp_config_id: None,
            mcp_servers: None,
            denied_shell_commands: Vec::new(),
            denied_mcp_tools: BTreeMap::new(),
            step: step.to_string(),
            template: template.to_string(),
            project,
            inputs_file,
            auto_approve_gates: gates_of(with),
            autonomous: with
                .get(WITH_AUTONOMOUS)
                .and_then(Value::as_bool)
                .unwrap_or(DEFAULT_AUTONOMOUS),
            headless: false,
            engine: with
                .get(WITH_ENGINE)
                .and_then(Value::as_str)
                .and_then(Engine::parse),
            effort: effort.map(str::to_string),
            agent_executor: AgentExecutor::Internal,
            project_checkout: project_checkout::is_project_flow(state),
            flow: state.def.id.clone(),
            flow_mcp: state.def.mcp.clone(),
        };
        let mut launch = launch;
        if let Some(policy) = policy {
            launch.autonomous = policy.autonomous;
            launch.auto_approve_gates = Some(policy.auto_approve_gates);
            launch.provider = policy.provider;
            launch.permission_mode = policy.permission_mode;
            launch.strict_mcp_config = policy.strict_mcp_config;
            launch.mcp_config_id = policy.mcp_config_id;
            launch.mcp_servers = policy.mcp_servers;
            launch.denied_shell_commands = policy.denied_shell_commands;
            launch.denied_mcp_tools = policy.denied_mcp_tools;
            launch.headless = policy.headless;
            if policy.external_agents {
                launch.agent_executor = AgentExecutor::External;
            }
        }
        if !launch.project_checkout {
            // The Unity MCP drives the one editor open on the test checkout: a worktree flow
            // (dev or bug lane) must not touch it.
            let tools = launch
                .denied_mcp_tools
                .entry(crate::models::constants::mcp_hub::UNITY_SERVER.to_string())
                .or_default();
            if !tools.iter().any(|tool| tool == UNITY_MCP_ALL_TOOLS) {
                tools.push(UNITY_MCP_ALL_TOOLS.to_string());
            }
        }
        match self.ports.sessions.start(&launch) {
            Ok(SessionStart::Started(session_id)) => {
                lock(&self.start_waits).remove(key);
                let mut runtime = self.store.read_runtime(repo, key)?;
                runtime.sessions.insert(effect.to_string(), session_id);
                self.store.save_runtime(repo, key, &runtime)
            }
            Ok(held @ (SessionStart::Busy | SessionStart::Queued)) => {
                if step.starts_with(MANUAL_PREFIX) {
                    self.journal(key, None, format!("{step} not started: {WORKSPACE_BUSY}"));
                } else {
                    let reason = if held == SessionStart::Busy {
                        format!(
                            "{WORKSPACE_BUSY} ({})",
                            crate::flows::lock::workspace_key(
                                self.store.vault_root(),
                                &launch.project.repo,
                                key
                            )
                        )
                    } else {
                        "queued by the session manager".to_string()
                    };
                    self.note_start_wait(key, step, reason);
                }
                Ok(())
            }
            Err(error) => self.pipeline_start_failed(key, effect, error.to_string()),
        }
    }

    /// Journals why `step` of run `key` is not started, once per change of reason (the reconcile
    /// retries every minute and would repeat the same line).
    fn note_start_wait(&self, key: &str, step: &str, reason: String) {
        let changed = {
            let mut waits = lock(&self.start_waits);
            if waits.get(key) == Some(&reason) {
                false
            } else {
                waits.insert(key.to_string(), reason.clone());
                true
            }
        };
        if changed {
            self.journal(key, None, format!("{step} waiting to start: {reason}"));
        }
    }

    /// Marks run `key` as being aborted and cancels its known sessions from a side thread, so a
    /// launch holding the key lock (or the native start guard) cannot delay the abort itself.
    pub fn begin_abort(self: &Arc<Self>, key: &str) {
        lock(&self.aborting).insert(key.to_string());
        let Ok((repo, _)) = self.load(key) else {
            return;
        };
        let sessions: Vec<String> = self
            .store
            .load_runtime(&repo, key)
            .sessions
            .into_values()
            .collect();
        if sessions.is_empty() {
            return;
        }
        let executor = self.clone();
        std::thread::spawn(move || {
            for session_id in sessions {
                executor.ports.sessions.cancel(&session_id);
            }
        });
    }

    /// Whether a start-wait reason is still remembered for run `key`.
    pub fn has_start_wait(&self, key: &str) -> bool {
        lock(&self.start_waits).contains_key(key)
    }

    /// The abort of run `key` is over (done or refused): pipeline starts are allowed again.
    pub fn end_abort(&self, key: &str) {
        lock(&self.aborting).remove(key);
        lock(&self.start_waits).remove(key);
    }

    /// A retried pipeline step continues the previous iteration's run when that run is paused,
    /// instead of starting the pipeline again from its first stage.
    fn resume_previous_run(
        &self,
        repo: &str,
        key: &str,
        effect: &str,
        step: &str,
        iteration: u32,
    ) -> anyhow::Result<bool> {
        if iteration == 0 || step.starts_with(MANUAL_PREFIX) {
            return Ok(false);
        }
        let previous = effect_id(step, iteration - 1, EffectName::StartPipeline.as_str());
        let mut runtime = self.store.read_runtime(repo, key)?;
        let Some(run_id) = runtime.sessions.get(&previous).cloned() else {
            return Ok(false);
        };
        if !self.ports.sessions.resume_paused(&run_id) {
            return Ok(false);
        }
        runtime.sessions.insert(effect.to_string(), run_id.clone());
        self.store.save_runtime(repo, key, &runtime)?;
        self.journal(key, None, format!("{step} resumed paused run {run_id}"));
        Ok(true)
    }

    fn pipeline_start_failed(
        self: &Arc<Self>,
        key: &str,
        effect: &str,
        reason: String,
    ) -> anyhow::Result<()> {
        self.journal(key, None, format!("pipeline could not start: {reason}"));
        self.deliver_locked(
            key,
            Event::PipelineFinished {
                effect_id: effect.to_string(),
                run_status: PipelineRunStatus::Failed,
                outputs: BTreeMap::new(),
                at: self.now(),
            },
        )
        .map(|_| ())
    }

    fn write_inputs(
        &self,
        repo: &str,
        state: &FlowState,
        step: &str,
        iteration: u32,
        with: &BTreeMap<String, Value>,
    ) -> anyhow::Result<PathBuf> {
        let body = self.ticket_body(pipeline_inputs::ticket_key(state));
        let report = pipeline_inputs::report_path(state, with)
            .and_then(|path| std::fs::read_to_string(path).ok());
        let inputs = pipeline_inputs::build(state, body.as_deref(), report.as_deref(), with);
        let dir = self.store.inputs_dir(repo, &state.key);
        std::fs::create_dir_all(&dir)?;
        let launch_id = self.ports.ids.new_run_id(self.ports.clock.as_ref());
        let file = dir.join(format!("{}-{iteration}-{launch_id}.json", file_safe(step)));
        std::fs::write(&file, ascii_json(&Value::Object(inputs)))?;
        Ok(file)
    }

    /// The note body of ticket `key`, the demand of a local ticket; `None` when the vault has no such note.
    fn ticket_body(&self, key: &str) -> Option<String> {
        let tickets = TicketStore::open(self.store.vault_root()).ok()?;
        tickets.get(key).ok().map(|(_, body, _)| body)
    }

    fn cancel_session(&self, repo: &str, state: &FlowState, step: &str) -> anyhow::Result<()> {
        let launches: Vec<String> = (0..=state.steps.get(step).map_or(0, |s| s.iteration))
            .map(|iteration| effect_id(step, iteration, EffectName::StartPipeline.as_str()))
            .collect();
        let mut runtime = self.store.read_runtime(repo, &state.key)?;
        let mut cancelled = false;
        for effect in launches {
            if let Some(session_id) = runtime.sessions.remove(&effect) {
                self.ports.sessions.cancel(&session_id);
                cancelled = true;
            }
        }
        if cancelled {
            self.store.save_runtime(repo, &state.key, &runtime)?;
        }
        Ok(())
    }

    /// Cancels the sessions of manual pipelines of run `key`.
    pub fn cancel_manual(&self, key: &str) {
        if self.stopping.load(Ordering::SeqCst) {
            return;
        }
        match self.forget_manual_sessions(key) {
            Ok(sessions) => {
                for session_id in sessions {
                    self.ports.sessions.cancel(&session_id);
                }
            }
            Err(error) => tracing::warn!(key, %error, "manual sessions not cancelled"),
        }
    }

    /// Removes the manual sessions from the runtime of run `key`, under its lock, and returns them.
    fn forget_manual_sessions(&self, key: &str) -> anyhow::Result<Vec<String>> {
        let guard = self.key_lock(key);
        let _held = lock(&guard);
        let (repo, _) = self.load(key)?;
        let mut runtime = self.store.read_runtime(&repo, key)?;
        let mut sessions = Vec::new();
        runtime.sessions.retain(|effect, session_id| {
            let manual = effect.starts_with(MANUAL_PREFIX);
            if manual {
                sessions.push(session_id.clone());
            }
            !manual
        });
        if !sessions.is_empty() {
            if let Err(error) = self.store.save_runtime(&repo, key, &runtime) {
                tracing::warn!(key, %error, "flow runtime not saved");
            }
        }
        Ok(sessions)
    }

    /// Asks "continue?" instead of starting a pipeline step for a ticket past its token ceiling.
    fn hold_for_ticket_ceiling(
        self: &Arc<Self>,
        key: &str,
        state: &FlowState,
        step: &str,
    ) -> anyhow::Result<bool> {
        let ticket = pipeline_inputs::ticket_key(state);
        let Some(hit) = self.ports.budget.ticket_ceiling(ticket) else {
            return Ok(false);
        };
        self.ports.bus.emit(
            TICKET_BUDGET_EVENT,
            serde_json::json!({
                "key": key,
                "ticket": ticket,
                "step": step,
                "what": hit.what,
                "used": hit.used,
                "limit": hit.limit,
            }),
        );
        self.deliver_locked(
            key,
            Event::TicketBudgetExceeded {
                step: step.to_string(),
                detail: hit.prompt,
                at: self.now(),
            },
        )?;
        Ok(true)
    }

    /// An approved "continue?" lifts the ceilings of the ticket before the step starts again.
    fn raise_ceiling_on_approval(&self, state: &FlowState, event: &Event) -> anyhow::Result<()> {
        let Event::HumanDecision { step, decision, .. } = event else {
            return Ok(());
        };
        let held = state.steps.get(step).is_some_and(|held| {
            held.status == StepStatus::WaitingHuman
                && held.reason.as_deref() == Some(StepReason::TicketBudget.as_str())
        });
        let approved = HumanDecision::parse(decision).is_some_and(HumanDecision::is_ok);
        if held && approved {
            self.ports
                .budget
                .raise_ticket_ceiling(pipeline_inputs::ticket_key(state))?;
        }
        Ok(())
    }

    fn create_inbox(
        &self,
        repo: &str,
        state: &FlowState,
        step: &str,
        prompt: Option<String>,
        choices: Vec<String>,
    ) -> anyhow::Result<()> {
        let iteration = state.steps.get(step).map_or(0, |s| s.iteration);
        let mut runtime = self.store.read_runtime(repo, &state.key)?;
        let known = runtime
            .inbox
            .iter()
            .any(|item| item.step == step && item.iteration == iteration);
        if known {
            return Ok(());
        }
        let id = [&state.key, step, &iteration.to_string()].join(ID_SEPARATOR);
        runtime.inbox.push(InboxItem {
            id,
            step: step.to_string(),
            iteration,
            prompt,
            choices,
            created_at: self.now(),
            resolved_at: None,
            session_id: None,
            context: inbox_context(state, step),
        });
        self.store.save_runtime(repo, &state.key, &runtime)
    }

    fn resolve_inbox(&self, repo: &str, key: &str, step: &str) -> anyhow::Result<()> {
        let mut runtime = self.store.read_runtime(repo, key)?;
        let now = self.now();
        for item in runtime
            .inbox
            .iter_mut()
            .filter(|item| item.step == step && item.resolved_at.is_none())
        {
            item.resolved_at = Some(now.clone());
        }
        self.store.save_runtime(repo, key, &runtime)
    }

    fn start_wait(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        effect: &str,
        step: &str,
        probe: &str,
        with: &BTreeMap<String, Value>,
    ) -> anyhow::Result<()> {
        let mut runtime = self.store.read_runtime(repo, &state.key)?;
        let record = WaitRecord {
            step: step.to_string(),
            probe: probe.to_string(),
            with: with.clone(),
            started_ms: self.ports.clock.now_ms(),
            state: None,
        };
        runtime.waits.insert(effect.to_string(), record.clone());
        self.store.save_runtime(repo, &state.key, &runtime)?;
        self.poll_wait(repo, &state.key, effect, &record)
    }

    /// Asks the probe whether its fact holds; delivers `WaitSatisfied` when it does.
    fn poll_wait(
        self: &Arc<Self>,
        repo: &str,
        key: &str,
        effect: &str,
        record: &WaitRecord,
    ) -> anyhow::Result<()> {
        if self.external_probe(repo, key, &record.probe) {
            return Ok(());
        }
        let Some(probe) = self.registry.probe(&record.probe) else {
            tracing::warn!(key, probe = %record.probe, "unknown wait probe");
            return Ok(());
        };
        let context = ProbeContext {
            key: key.to_string(),
            now_ms: self.ports.clock.now_ms(),
            started_ms: record.started_ms,
            last_state: record.state.clone(),
            pr_status: self.registry.pr_status_source(),
        };
        let outcome = probe.poll(&context, &record.with);
        let mut runtime = self.store.read_runtime(repo, key)?;
        if !outcome.satisfied {
            self.remember_probe_state(&mut runtime, repo, key, effect, outcome.state)?;
            return Ok(());
        }
        runtime.waits.remove(effect);
        self.store.save_runtime(repo, key, &runtime)?;
        self.deliver_locked(
            key,
            Event::WaitSatisfied {
                effect_id: effect.to_string(),
                outputs: outcome.outputs,
                at: self.now(),
            },
        )
        .map(|_| ())
    }

    /// Stores the probe's state in its wait record when it changed.
    pub(super) fn remember_probe_state(
        &self,
        runtime: &mut Runtime,
        repo: &str,
        key: &str,
        effect: &str,
        state: Option<Value>,
    ) -> anyhow::Result<()> {
        let Some(stored) = runtime.waits.get_mut(effect) else {
            return Ok(());
        };
        if stored.state == state {
            return Ok(());
        }
        stored.state = state;
        self.store.save_runtime(repo, key, runtime)
    }

    /// Re-checks every run that can still change.
    pub fn reconcile_all(self: &Arc<Self>) -> usize {
        self.reconcile_owner_first(None)
    }

    /// Like [`Self::reconcile_all`], but the flow whose runtime holds `owner_id` goes first.
    pub fn reconcile_owner_first(self: &Arc<Self>, owner_id: Option<&str>) -> usize {
        if self.stopping.load(Ordering::SeqCst) {
            return 0;
        }
        let mut active: Vec<IndexEntry> = self.store.index_active().into_values().collect();
        self.restore_resources(&active);
        if let Some(owner_id) = owner_id {
            if let Some(position) = active.iter().position(|entry| {
                self.store
                    .load_runtime(&entry.repo, &entry.key)
                    .sessions
                    .values()
                    .any(|id| id == owner_id)
            }) {
                let owner = active.remove(position);
                active.insert(0, owner);
            }
        }
        let active: Vec<String> = active.into_iter().map(|entry| entry.key).collect();
        for key in &active {
            if let Err(error) = self.reconcile(key) {
                tracing::warn!(key = %key, %error, "flow reconcile failed");
            }
        }
        active.len()
    }

    /// The resources of the daemon (the Unity editor lock).
    pub fn resources(&self) -> &ResourceManager {
        &self.resources
    }

    /// The resource key (`unity-editor:<project id>`) and name a step of `state` needs.
    fn resource_of(&self, state: &FlowState, step: &Step) -> Option<(String, String)> {
        let name = step.resource.clone().or_else(|| {
            let template = step.use_.as_deref().unwrap_or_default();
            (project_checkout::is_project_flow(state)
                && step.kind == StepKind::Pipeline
                && project_checkout::needs_main_checkout(template))
            .then(|| resource::UNITY_EDITOR.to_string())
        })?;
        let project = self.ports.sessions.project_for(&state.ticket)?;
        Some((unity_lock::resource_key(&name, &project.id), name))
    }

    /// What run `state` does with resources: the key it holds (its pipeline step runs) and the
    /// key it waits for.
    fn resource_role(&self, state: &FlowState) -> (Option<String>, Option<String>) {
        let none = (None, None);
        if project_checkout::is_project_flow(state) {
            return self.project_role(state);
        }
        let Some(rid) = state.current.as_ref() else {
            return none;
        };
        let (Some(step_state), Some(step)) = (state.steps.get(rid), step_at_cursor(state)) else {
            return none;
        };
        if step.kind != StepKind::Pipeline || !rid.ends_with(&step.id) {
            return none;
        }
        let Some((key, _)) = self.resource_of(state, &step) else {
            return none;
        };
        match step_state.status {
            StepStatus::Running => (Some(key), None),
            StepStatus::WaitingExternal
                if project_checkout::wants_resource(state.status)
                    && step_state
                        .reason
                        .as_deref()
                        .is_some_and(|reason| reason.starts_with(resource::REASON_PREFIX)) =>
            {
                (None, Some(key))
            }
            _ => none,
        }
    }

    fn resource_holder(&self, state: &FlowState) -> ResourceHolder {
        ResourceHolder {
            flow_key: state.key.clone(),
            ticket_key: pipeline_inputs::ticket_key(state).to_string(),
            step_id: state.current.clone().unwrap_or_default(),
            since: self.now(),
        }
    }

    /// Takes the resource of the step about to start. `Some(name)` when it is held by another
    /// run: the caller parks the step.
    fn wait_for_resource(self: &Arc<Self>, state: &FlowState, step: &str) -> Option<String> {
        if step.starts_with(MANUAL_PREFIX) || state.current.as_deref() != Some(step) {
            return None;
        }
        let definition = step_at_cursor(state)?;
        let (resource, name) = self.resource_of(state, &definition)?;
        let (answer, change) = self
            .resources
            .acquire(&resource, self.resource_holder(state));
        self.announce(change.into_iter().collect());
        (answer == Acquire::Busy).then_some(name)
    }

    /// Frees what run `state` no longer holds or waits for.
    fn sync_resources(self: &Arc<Self>, state: &FlowState) {
        let (holds, waiting) = self.resource_role(state);
        let changes = self
            .resources
            .sync(&state.key, holds.as_deref(), waiting.as_deref());
        self.announce(changes);
    }

    /// Rebuilds the holders from the persisted runs: a running pipeline step with a resource holds it.
    fn restore_resources(self: &Arc<Self>, active: &[IndexEntry]) {
        for entry in active {
            let Ok((_, state)) = self.load(&entry.key) else {
                continue;
            };
            if let (Some(resource), _) = self.resource_role(&state) {
                let (_, change) = self
                    .resources
                    .claim(&resource, self.resource_holder(&state));
                self.announce(change.into_iter().collect());
            }
        }
    }

    /// Publishes `unity.lock_changed` for each change and wakes the waiters of freed resources.
    fn announce(self: &Arc<Self>, changes: Vec<Change>) {
        let mut wake: Vec<String> = Vec::new();
        for change in changes {
            self.ports.bus.emit(
                unity_lock::EVENT_LOCK_CHANGED,
                serde_json::to_value(&change).unwrap_or_default(),
            );
            if change.released {
                wake.extend(change.waiting);
            }
        }
        if wake.is_empty() || self.stopping.load(Ordering::SeqCst) {
            return;
        }
        let executor = self.clone();
        let worker = std::thread::spawn(move || {
            for key in wake {
                if let Err(error) = executor.reconcile(&key) {
                    tracing::debug!(key = %key, %error, "waiter not woken");
                }
            }
        });
        let mut workers = lock(&self.action_workers);
        workers.retain(|worker| !worker.is_finished());
        workers.push(worker);
    }

    /// Frees a resource whoever holds it, journals it on the holder's run and publishes the change.
    /// `None` when nobody held it.
    pub fn release_resource(self: &Arc<Self>, resource: &str) -> Option<ResourceHolder> {
        let (holder, change) = self.resources.force_release(resource)?;
        self.journal(
            &holder.flow_key,
            Some("api"),
            format!("resource {resource} released by hand"),
        );
        self.announce(vec![change]);
        Some(holder)
    }

    /// Idempotent resync: sessions, waits, budget, lost effects.
    pub fn reconcile(self: &Arc<Self>, key: &str) -> anyhow::Result<()> {
        let _transition = self.transition()?;
        let guard = self.key_lock(key);
        let _held = lock(&guard);
        let (repo, state) = self.load(key)?;
        self.end_project_checkout(&repo, &state);
        self.reconcile_manual(&repo, key)?;
        let Some(step_id) = state.current.clone() else {
            return Ok(());
        };
        let (Some(step_state), Some(step)) = (state.steps.get(&step_id), step_at_cursor(&state))
        else {
            return Ok(());
        };
        let iteration = step_state.iteration;
        match (step.kind, step_state.status) {
            (StepKind::Pipeline, StepStatus::Running) => {
                self.reconcile_pipeline(&repo, &state, &step_id, iteration, &step)
            }
            (StepKind::Pipeline | StepKind::Action, StepStatus::WaitingExternal)
                if state.pause_requested =>
            {
                Ok(())
            }
            (StepKind::Pipeline, StepStatus::WaitingExternal)
                if step_state.reason.as_deref() == Some(StepReason::Budget.as_str()) =>
            {
                self.retry_when_budget_allows(key, &step_id, &step)
            }
            (StepKind::Pipeline, StepStatus::WaitingExternal)
                if step_state
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.starts_with(resource::REASON_PREFIX)) =>
            {
                self.retry_when_resource_free(&state, &step_id, &step)
            }
            (StepKind::Action, StepStatus::WaitingExternal)
                if project_checkout::waits_for_project(&state) =>
            {
                self.retry_project_when_free(&state, &step_id)
            }
            (StepKind::Pipeline, StepStatus::WaitingHuman)
                if step_state.reason.as_deref() == Some(StepReason::TicketBudget.as_str()) =>
            {
                self.create_inbox(
                    &repo,
                    &state,
                    &step_id,
                    step_state.detail.clone(),
                    vec![
                        HumanDecision::Approve.as_str().to_string(),
                        HumanDecision::Reject.as_str().to_string(),
                    ],
                )
            }
            (StepKind::Action, StepStatus::Running) => {
                let effect = effect_id(&step_id, iteration, EffectName::RunAction.as_str());
                self.spawn_action(ActionJob {
                    key: key.to_string(),
                    repo,
                    effect_id: effect,
                    name: step.use_.clone().unwrap_or_default(),
                    with: step.with,
                });
                Ok(())
            }
            (StepKind::Human, StepStatus::WaitingHuman) => {
                self.create_inbox(&repo, &state, &step_id, step.prompt.clone(), step.choices)
            }
            (StepKind::Wait, StepStatus::WaitingExternal) => {
                self.reconcile_wait(&repo, &state, &step_id, iteration, &step)
            }
            _ => Ok(()),
        }
    }

    fn reconcile_pipeline(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        step_id: &str,
        iteration: u32,
        step: &Step,
    ) -> anyhow::Result<()> {
        let key = state.key.as_str();
        let effect = effect_id(step_id, iteration, EffectName::StartPipeline.as_str());
        let runtime = self.store.read_runtime(repo, key)?;
        let Some(session_id) = runtime.sessions.get(&effect) else {
            let ticket_key = pipeline_inputs::ticket_key(state);
            if let Some(found) = self.ports.sessions.live_run_of(key, ticket_key, step_id) {
                let mut runtime = self.store.load_runtime(repo, key);
                runtime.sessions.insert(effect, found);
                return self.store.save_runtime(repo, key, &runtime);
            }
            let template = step.use_.clone().unwrap_or_default();
            let effort = state
                .is_retry(step_id)
                .then_some(step.retry_effort.as_deref())
                .flatten();
            return self
                .start_pipeline(repo, state, &effect, step_id, &template, &step.with, effort);
        };
        let event = match self.ports.sessions.state(session_id) {
            SessionState::Running => {
                return self.sync_agent_question(repo, state, step_id, session_id)
            }
            SessionState::Ended {
                run_status,
                outputs,
            } => Event::PipelineFinished {
                effect_id: effect,
                run_status: PipelineRunStatus::from(run_status),
                outputs,
                at: self.now(),
            },
            SessionState::Gone => Event::PipelineOrphaned {
                effect_id: effect,
                at: self.now(),
            },
        };
        self.deliver_locked(key, event).map(|_| ())
    }

    /// Mirrors the question of the agent of a running step: the step keeps running and its slot,
    /// shows the question and gets an inbox entry; the answer clears both.
    fn sync_agent_question(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        step_id: &str,
        session_id: &str,
    ) -> anyhow::Result<()> {
        let key = state.key.as_str();
        let row = state.steps.get(step_id);
        let waiting = row
            .is_some_and(|row| row.reason.as_deref() == Some(StepReason::AgentQuestion.as_str()));
        match self.ports.sessions.pending_question(session_id) {
            Some(question) => {
                self.create_question_inbox(repo, state, step_id, &question)?;
                let known = waiting
                    && row.is_some_and(|row| row.detail.as_deref() == Some(&question.summary));
                if known {
                    return Ok(());
                }
                self.deliver_locked(
                    key,
                    Event::AgentQuestion {
                        step: step_id.to_string(),
                        detail: question.summary,
                        at: self.now(),
                    },
                )
                .map(|_| ())
            }
            None if waiting => self
                .deliver_locked(
                    key,
                    Event::AgentAnswered {
                        step: step_id.to_string(),
                        at: self.now(),
                    },
                )
                .map(|_| ()),
            None => Ok(()),
        }
    }

    fn create_question_inbox(
        &self,
        repo: &str,
        state: &FlowState,
        step: &str,
        question: &PendingAgentQuestion,
    ) -> anyhow::Result<()> {
        let iteration = state.steps.get(step).map_or(0, |s| s.iteration);
        let id = [
            state.key.as_str(),
            step,
            &iteration.to_string(),
            &question.tool_use_id,
        ]
        .join(ID_SEPARATOR);
        let mut runtime = self.store.read_runtime(repo, &state.key)?;
        if runtime.inbox.iter().any(|item| item.id == id) {
            return Ok(());
        }
        runtime.inbox.push(InboxItem {
            id,
            step: step.to_string(),
            iteration,
            prompt: Some(question.summary.clone()),
            choices: Vec::new(),
            created_at: self.now(),
            resolved_at: None,
            session_id: Some(question.session_id.clone()),
            context: None,
        });
        self.store.save_runtime(repo, &state.key, &runtime)
    }

    /// Retries a step waiting for a resource once the resource can go to it.
    fn retry_when_resource_free(
        self: &Arc<Self>,
        state: &FlowState,
        step_id: &str,
        step: &Step,
    ) -> anyhow::Result<()> {
        if let Some((resource, _)) = self.resource_of(state, step) {
            if !self.grant_ready(&resource, &state.key) {
                return Ok(());
            }
        }
        self.send_retry(&state.key, step_id)
    }

    fn send_retry(self: &Arc<Self>, key: &str, step_id: &str) -> anyhow::Result<()> {
        self.deliver_locked(
            key,
            Event::Retry {
                step: step_id.to_string(),
                at: self.now(),
            },
        )
        .map(|_| ())
    }

    fn retry_project_when_free(
        self: &Arc<Self>,
        state: &FlowState,
        step_id: &str,
    ) -> anyhow::Result<()> {
        if let Some(resource) = self.project_resource(state) {
            if !self.grant_ready(&resource, &state.key) {
                return Ok(());
            }
        }
        self.send_retry(&state.key, step_id)
    }

    fn retry_when_budget_allows(
        self: &Arc<Self>,
        key: &str,
        step_id: &str,
        step: &Step,
    ) -> anyhow::Result<()> {
        let template = step.use_.clone().unwrap_or_default();
        if !self.ports.budget.allows(&template) {
            return Ok(());
        }
        self.send_retry(key, step_id)
    }

    fn reconcile_wait(
        self: &Arc<Self>,
        repo: &str,
        state: &FlowState,
        step_id: &str,
        iteration: u32,
        step: &Step,
    ) -> anyhow::Result<()> {
        let key = state.key.as_str();
        let effect = effect_id(step_id, iteration, EffectName::StartWait.as_str());
        let runtime = self.store.read_runtime(repo, key)?;
        match runtime.waits.get(&effect) {
            Some(record) => self.poll_wait(repo, key, &effect, record),
            None => {
                let probe = step.use_.clone().unwrap_or_default();
                self.start_wait(repo, state, &effect, step_id, &probe, &step.with)
            }
        }
    }

    /// Reports the end of sessions started by manual requests, then forgets them.
    fn reconcile_manual(self: &Arc<Self>, repo: &str, key: &str) -> anyhow::Result<()> {
        let runtime: Runtime = self.store.read_runtime(repo, key)?;
        let manual: Vec<(String, String)> = runtime
            .sessions
            .iter()
            .filter(|(effect, _)| effect.starts_with(MANUAL_PREFIX))
            .map(|(effect, session)| (effect.clone(), session.clone()))
            .collect();
        for (effect, session_id) in manual {
            let (run_status, outputs) = match self.ports.sessions.state(&session_id) {
                SessionState::Running => continue,
                SessionState::Ended {
                    run_status,
                    outputs,
                } => (PipelineRunStatus::from(run_status), outputs),
                SessionState::Gone => (PipelineRunStatus::Orphaned, BTreeMap::new()),
            };
            let outcome = self.deliver_locked(
                key,
                Event::PipelineFinished {
                    effect_id: effect.clone(),
                    run_status,
                    outputs,
                    at: self.now(),
                },
            );
            match outcome {
                Ok(_) => {}
                Err(error) if error.downcast_ref::<FlowEngineError>().is_some() => {
                    tracing::debug!(key, %error, "manual pipeline result dropped");
                }
                Err(error) => {
                    tracing::warn!(key, %error, "manual pipeline result kept for a retry");
                    continue;
                }
            }
            let mut fresh = self.store.read_runtime(repo, key)?;
            fresh.sessions.remove(&effect);
            self.store.save_runtime(repo, key, &fresh)?;
        }
        Ok(())
    }
}

/// Allow-listed outputs of the latest finished step that has some, tagged with that step's id.
/// None for a budget-held step: its prompt is the budget detail, not a previous step's verdict.
fn inbox_context(state: &FlowState, gate: &str) -> Option<Value> {
    if state.steps.get(gate).and_then(|s| s.reason.as_deref())
        == Some(StepReason::TicketBudget.as_str())
    {
        return None;
    }
    let (step_id, mut context) = state
        .steps
        .iter()
        .filter(|(id, step)| id.as_str() != gate && step.status == StepStatus::Done)
        .map(|(id, step)| {
            let context: serde_json::Map<String, Value> = CONTEXT_OUTPUT_KEYS
                .iter()
                .filter_map(|key| Some(((*key).to_string(), step.outputs.get(*key)?.clone())))
                .collect();
            (id, step.finished_at.clone(), context)
        })
        .filter(|(_, _, context)| !context.is_empty())
        .max_by(|left, right| left.1.cmp(&right.1))
        .map(|(id, _, context)| (id, context))?;
    context.insert(
        CONTEXT_FROM_STEP.to_string(),
        Value::String(step_id.clone()),
    );
    Some(Value::Object(context))
}

/// Whether a pull request status document reports the `merged` state.
pub(super) fn status_is_merged(status: &Value) -> bool {
    status
        .get(KEY_STATE)
        .and_then(Value::as_str)
        .and_then(PrState::from_wire)
        == Some(PrState::Merged)
}

#[cfg(test)]
#[path = "../../tests/unit/executor_tests.rs"]
mod tests;

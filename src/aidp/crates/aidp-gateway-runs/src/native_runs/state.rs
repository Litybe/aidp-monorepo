//! Native run state: the run state and the daemon's view of it, one database row.
//! Every transition goes through [`RunStore`], which writes both in one transaction.

use super::agent_board::AgentBoard;
use super::autonomy::{reply_assumptions, reply_escalations};
use super::dispatch::stage_dir;
use super::scope_guard;
use crate::models::constants::native_shutdown::SUSPENDED_STORE;
use crate::models::enums::native_reason::NativeReason;
use crate::models::enums::{
    RunMachineEffect, RunMachineEvent, StageMachineEffect, StageMachineEvent,
};
use crate::models::native_reply_envelope::NativeReplyEnvelope;
use crate::models::NativeStageMachineState;
use crate::native_run_machine::NativeRunMachine;
use crate::native_stage_machine::NativeStageMachine;
use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_core::clock::{Clock, SystemClock};
use aidp_core::cost::PriceTable;
use aidp_core::domain_error::DomainError;
use aidp_core::models::assumption::Assumption;
use aidp_core::models::constants::run_purge::DETAIL_PURGED_REFUSAL;
use aidp_core::models::enums::run_error::RunError;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::run_journal_entry::RunJournalEntry;
use aidp_core::models::run_record::NativeColumns;
use aidp_core::plan::{ScheduleState, TaskStatus};
use aidp_core::{
    models::{
        enums::gate_decision_kind::GateDecisionKind,
        run_state::{RunCost, RunState, StageStatus, StageUsage},
    },
    run,
};
use aidp_fsm::Machine;
use aidp_gateway_base::models::enums::native_stage_status::NativeStageStatus;
use aidp_gateway_base::models::native_run_start::StartNativeRun;
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::native_stage_view::NativeStageView;
use aidp_state::db::StateDb;
use aidp_util::sync::lock;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

const UNKNOWN_MODEL: &str = "unknown";

/// What the executor thread of a run shares with the API: cancellation, live sessions, gate wake-ups.
#[derive(Default)]
pub struct RunControl {
    cancelled: AtomicBool,
    suspended: AtomicBool,
    permission_fallback: AtomicBool,
    live_sessions: Mutex<HashSet<String>>,
    gate_wait: Mutex<()>,
    gate_changed: Condvar,
    /// Agent jobs a host runs for this run; empty unless the run uses external agents.
    pub board: AgentBoard,
}

impl RunControl {
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.is_suspended()
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended.load(Ordering::SeqCst)
    }

    /// Stops executor loops without turning a restart into a user cancellation.
    pub fn suspend(&self) {
        self.suspended.store(true, Ordering::SeqCst);
        self.wake();
    }

    /// Flags the run cancelled and wakes a thread parked on a gate.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.wake();
    }

    /// Explicit policy always wins; an unspecified policy keeps the historical fallback.
    pub fn permission_mode(&self, requested: Option<PermissionMode>) -> PermissionMode {
        if let Some(requested) = requested {
            requested
        } else if self.permission_fallback.load(Ordering::SeqCst) {
            PermissionMode::STAGE_FALLBACK
        } else {
            PermissionMode::STAGE_PREFERRED
        }
    }

    /// Makes every later stage session of the run ask for the fallback permission mode.
    pub fn fall_back_permission(&self) {
        self.permission_fallback.store(true, Ordering::SeqCst);
    }

    pub fn track_session(&self, session_id: &str) {
        lock(&self.live_sessions).insert(session_id.to_string());
    }

    pub fn untrack_session(&self, session_id: &str) {
        lock(&self.live_sessions).remove(session_id);
    }

    pub fn live_sessions(&self) -> Vec<String> {
        lock(&self.live_sessions).iter().cloned().collect()
    }

    /// Wakes the thread waiting on a gate, after an approval or a cancel.
    pub fn wake(&self) {
        let _guard = lock(&self.gate_wait);
        self.gate_changed.notify_all();
    }

    /// Parks the caller until [`RunControl::wake`] or `timeout`.
    pub fn wait_for_wake(&self, timeout: Duration) {
        let guard = lock(&self.gate_wait);
        let _ = self.gate_changed.wait_timeout(guard, timeout);
    }
}

struct Inner {
    frozen: bool,
    state: RunState,
    view: NativeRunView,
}

/// The single writer of a run's state row.
pub struct RunStore {
    database: Arc<StateDb>,
    writer: Mutex<()>,
    inner: Mutex<Inner>,
}

fn now() -> String {
    SystemClock.now_rfc3339()
}

fn columns_of(view: &NativeRunView) -> anyhow::Result<NativeColumns> {
    Ok(NativeColumns {
        status: view.status.as_str().to_string(),
        is_final: view.status.is_terminal(),
        ended_at: view.ended_at.clone(),
        json: serde_json::to_string(view)?,
    })
}

/// The view persisted in `runs.native`, as stored; `None` when there is none or it does not parse.
pub fn stored_view(native: Option<&str>) -> Option<NativeRunView> {
    serde_json::from_str(native?).ok()
}

/// The stored view of a run, with the autonomy fields read from the state it belongs to.
fn view_of(text: Option<&str>, state: &RunState, run_id: &str) -> anyhow::Result<NativeRunView> {
    let text = text.ok_or_else(|| anyhow::anyhow!("run `{run_id}` has no daemon view"))?;
    let mut view: NativeRunView = serde_json::from_str(text)?;
    view.autonomous = state.autonomous || view.request.autonomous;
    view.assumptions = state.assumptions.clone();
    view.escalations = state.escalations.clone();
    Ok(view)
}

fn state_stage<'a>(
    state: &'a mut RunState,
    name: &str,
) -> Option<&'a mut aidp_core::models::run_state::StageState> {
    state.stages.iter_mut().find(|stage| stage.name == name)
}

impl RunStore {
    /// Wraps a freshly initialised run, with one pending row per stage.
    pub fn create(
        state: RunState,
        request: &StartNativeRun,
        workspace: PathBuf,
    ) -> anyhow::Result<RunStore> {
        let database = run::database_for(state.vault_root.as_deref(), &state.workspace_root)?;
        Self::create_in(database, state, request, workspace)
    }

    /// [`RunStore::create`] writing to `database`, the one the daemon serves.
    pub fn create_in(
        database: Arc<StateDb>,
        state: RunState,
        request: &StartNativeRun,
        workspace: PathBuf,
    ) -> anyhow::Result<RunStore> {
        let mut state = state;
        state.autonomous = request.autonomous;
        let view = NativeRunView {
            run_id: state.run_id.clone(),
            template_id: state.pipeline_id.clone(),
            status: RunStatus::Pending,
            reason: None,
            workspace,
            run_dir: state.run_dir.clone(),
            request: request.clone(),
            pending_gate: None,
            started_at: state.started_at.clone(),
            ended_at: None,
            plan: state.plan.clone(),
            stages: state
                .stages
                .iter()
                .map(|stage| NativeStageView::pending(&stage.name))
                .collect(),
            autonomous: request.autonomous,
            assumptions: Vec::new(),
            escalations: Vec::new(),
            detail_purged: false,
        };
        let columns = columns_of(&view)?;
        let run_id = state.run_id.clone();
        let stored = run::find(&database, &run_id)?.is_some();
        let (state, view) = if stored {
            let (committed, ()) = run::update_native(&database, &run_id, |fresh, stored_view| {
                if stored_view.is_some() {
                    return Err(anyhow::Error::new(RunError::Conflict(format!(
                        "run {} already has a daemon view",
                        fresh.run_id
                    ))));
                }
                *fresh = state;
                Ok((columns, ()))
            })?;
            (committed, view)
        } else {
            run::create_in(&database, &state, Some(&columns))?;
            (state, view)
        };
        Ok(RunStore {
            database,
            writer: Mutex::new(()),
            inner: Mutex::new(Inner {
                frozen: false,
                state,
                view,
            }),
        })
    }

    /// The folder the write guard leaves alone in the run's workspace.
    pub fn write_exemption(&self) -> Option<String> {
        let vault_root = self.vault_root();
        self.read_view(|view| {
            scope_guard::write_exemption(&view.workspace, &view.run_dir, vault_root.as_deref())
        })
    }

    /// Loads a run from the database; an error when it holds no daemon view of `run_id`.
    pub fn open(database: &Arc<StateDb>, run_id: &str) -> anyhow::Result<RunStore> {
        let record = run::find(database, run_id)?.ok_or_else(|| {
            DomainError::NotFound(format!("no run `{run_id}` in the state database"))
        })?;
        let view_text = record
            .native
            .ok_or_else(|| DomainError::NotFound(format!("run `{run_id}` has no daemon view")))?;
        let state = record.state;
        let view = view_of(Some(&view_text), &state, run_id)?;
        if view.detail_purged {
            return Err(
                DomainError::Conflict(format!("{DETAIL_PURGED_REFUSAL}: run {run_id}")).into(),
            );
        }
        Ok(RunStore {
            database: database.clone(),
            writer: Mutex::new(()),
            inner: Mutex::new(Inner {
                frozen: false,
                state,
                view,
            }),
        })
    }

    pub fn run_id(&self) -> String {
        lock(&self.inner).view.run_id.clone()
    }

    pub fn view(&self) -> NativeRunView {
        lock(&self.inner).view.clone()
    }

    pub fn state(&self) -> RunState {
        lock(&self.inner).state.clone()
    }

    /// The vault holding the run, without cloning the state.
    pub fn vault_root(&self) -> Option<PathBuf> {
        lock(&self.inner).state.vault_root.clone()
    }

    /// The compiled pipeline of the run, without cloning the state.
    pub fn pipeline_path(&self) -> PathBuf {
        lock(&self.inner).state.pipeline_path.clone()
    }

    /// Directory of `stage`: the one its state names, else under the run directory.
    pub fn stage_dir(&self, stage: &str) -> PathBuf {
        let inner = lock(&self.inner);
        stage_dir(&inner.view.run_dir, &inner.state.stages, stage)
    }

    /// Reads from the view under the lock without cloning it; `read` must be quick.
    pub fn read_view<R>(&self, read: impl FnOnce(&NativeRunView) -> R) -> R {
        read(&lock(&self.inner).view)
    }

    /// The directory of the run.
    pub fn run_dir(&self) -> PathBuf {
        self.read_view(|view| view.run_dir.clone())
    }

    /// The request the run was started with.
    pub fn request(&self) -> StartNativeRun {
        self.read_view(|view| view.request.clone())
    }

    /// Keeps the last durable state intact while stopped executor threads unwind.
    pub fn freeze(&self) {
        let _writer = lock(&self.writer);
        lock(&self.inner).frozen = true;
    }

    /// Applies `change` to the stored state and view as they are now, in one transaction, then
    /// takes what was committed as the in-memory copy. `change` must be pure and fast: it runs
    /// inside the database transaction and must not call back into this store or the database.
    fn try_update<R>(
        &self,
        change: impl FnOnce(&mut RunState, &mut NativeRunView) -> anyhow::Result<R>,
    ) -> anyhow::Result<R> {
        self.try_update_journaled(|state, view, _| change(state, view))
    }

    /// [`Self::try_update`] where `change` also lists the journal rows the same transaction appends.
    fn try_update_journaled<R>(
        &self,
        change: impl FnOnce(
            &mut RunState,
            &mut NativeRunView,
            &mut Vec<RunJournalEntry>,
        ) -> anyhow::Result<R>,
    ) -> anyhow::Result<R> {
        let _writer = lock(&self.writer);
        let run_id = {
            let inner = lock(&self.inner);
            anyhow::ensure!(!inner.frozen, SUSPENDED_STORE);
            inner.view.run_id.clone()
        };
        let mut committed_view = None;
        let (state, result) =
            run::update_native_journaled(&self.database, &run_id, |state, native, journal| {
                let mut view = view_of(native, state, &run_id)?;
                let result = change(state, &mut view, journal)?;
                let columns = columns_of(&view)?;
                committed_view = Some(view);
                Ok((columns, result))
            })?;
        let mut inner = lock(&self.inner);
        inner.state = state;
        if let Some(view) = committed_view {
            inner.view = view;
        }
        Ok(result)
    }

    fn update<R>(
        &self,
        change: impl FnOnce(&mut RunState, &mut NativeRunView) -> R,
    ) -> anyhow::Result<R> {
        self.try_update(|state, view| Ok(change(state, view)))
    }

    pub fn status(&self) -> RunStatus {
        lock(&self.inner).view.status
    }

    /// Moves the run through the run machine and stores the new status, `reason` and, for a final
    /// status, `ended_at`, with the journal row, in one transaction. A refused event changes nothing.
    pub fn transition(&self, event: RunMachineEvent, reason: Option<String>) -> anyhow::Result<()> {
        self.transition_with(event, reason, |_, _, _| Ok(()))
    }

    fn transition_with(
        &self,
        event: RunMachineEvent,
        reason: Option<String>,
        extra: impl FnOnce(
            &mut RunState,
            &mut NativeRunView,
            &mut Vec<RunJournalEntry>,
        ) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let effects = self.try_update_journaled(|state, view, journal| {
            let previous = view.status;
            let (status, effects) =
                NativeRunMachine::advance(previous, event).map_err(|reject| {
                    tracing::warn!(code = reject.code(), run = %view.run_id, status = previous.as_str(), ?event, "run transition refused");
                    anyhow::Error::from(DomainError::Conflict(format!(
                        "{}: run {} is {}",
                        reject.code(),
                        view.run_id,
                        previous.as_str()
                    )))
                })?;
            view.status = status;
            view.reason = reason;
            view.ended_at = status.is_terminal().then(now);
            if status.is_terminal() {
                view.pending_gate = None;
                state.pending_gate = None;
            }
            extra(state, view, journal)?;
            if status != previous {
                journal.push(RunJournalEntry {
                    stage_row: None,
                    event: event.code(),
                    to_state: status.code(),
                });
            }
            Ok(effects)
        })?;
        if effects.contains(&RunMachineEffect::RecordEnded) {
            let state = lock(&self.inner).state.clone();
            aidp_gateway_sessions::pixellab_usage::record_run(&state);
            aidp_core::obsidian::refresh_knowledge_of_run(&state);
        }
        Ok(())
    }

    /// Moves the row `name` through the stage machine, appending its journal row; `Err` when refused.
    fn advance_row(
        view: &mut NativeRunView,
        journal: &mut Vec<RunJournalEntry>,
        name: &str,
        event: StageMachineEvent,
    ) -> anyhow::Result<Vec<StageMachineEffect>> {
        let position = view.stage_position_or_insert(name);
        let row = &mut view.stages[position];
        let current = NativeStageMachineState {
            status: row.status,
            resumed: row.resumed,
        };
        let (next, effects) = NativeStageMachine::advance(current, event).map_err(|reject| {
            tracing::warn!(
                code = reject.code(),
                stage = name,
                status = row.status.as_str(),
                ?event,
                "stage transition refused"
            );
            anyhow::Error::from(DomainError::Conflict(format!(
                "{}: stage {name} is {}",
                reject.code(),
                row.status.as_str()
            )))
        })?;
        row.status = next.status;
        row.resumed = next.resumed;
        if next != current {
            journal.push(RunJournalEntry {
                stage_row: Some(position),
                event: event.code(),
                to_state: next.status.code(),
            });
        }
        Ok(effects)
    }

    /// True for a late reply, failure or cancel of a row a human reset or skipped meanwhile.
    fn is_late(view: &NativeRunView, name: &str, event: StageMachineEvent) -> bool {
        let Some(row) = view.stage(name) else {
            return false;
        };
        let current = NativeStageMachineState {
            status: row.status,
            resumed: row.resumed,
        };
        matches!(
            event,
            StageMachineEvent::Settled | StageMachineEvent::Failed | StageMachineEvent::Cancelled
        ) && matches!(
            row.status,
            NativeStageStatus::Pending | NativeStageStatus::Skipped
        ) && NativeStageMachine::advance(current, event).is_err()
    }

    /// Adds the knowledge blocks of stages not frozen yet; a stage already frozen keeps its block.
    pub fn merge_stage_knowledge(&self, blocks: BTreeMap<String, String>) -> anyhow::Result<()> {
        self.update(|state, _| {
            for (stage, block) in blocks {
                state.stage_knowledge.entry(stage).or_insert(block);
            }
        })
    }

    /// Sets the model the remaining stages of the run use.
    pub fn set_model(&self, model: &str) -> anyhow::Result<()> {
        self.update(|_, view| view.request.model = Some(model.to_string()))
    }

    pub fn row_status(&self, name: &str) -> Option<NativeStageStatus> {
        lock(&self.inner).view.stage(name).map(|row| row.status)
    }

    pub fn row(&self, name: &str) -> Option<NativeStageView> {
        lock(&self.inner).view.stage(name).cloned()
    }

    /// Marks a row running; the state file shows plain stages as `in_progress`.
    pub fn begin(&self, name: &str) -> anyhow::Result<()> {
        self.try_update_journaled(|state, view, journal| {
            Self::advance_row(view, journal, name, StageMachineEvent::Began)?;
            let row = view.stage_or_insert(name);
            row.reason = None;
            row.finished_at = None;
            row.started_at.get_or_insert_with(now);
            if let Some(stage) = state_stage(state, name) {
                stage.status = StageStatus::InProgress;
                stage.started_at.get_or_insert_with(now);
            }
            Ok(())
        })
    }

    /// Records a launched session on its row.
    pub fn attach_session(&self, name: &str, session_id: &str) -> anyhow::Result<()> {
        self.update(|_, view| {
            let row = view.stage_or_insert(name);
            row.attempts += 1;
            row.session_ids.push(session_id.to_string());
        })
    }

    /// Accepts a reply: the row is done and the stage state takes the envelope.
    pub fn settle(
        &self,
        name: &str,
        envelope: &NativeReplyEnvelope,
        usage: Option<&StageUsage>,
        duration_ms: u64,
    ) -> anyhow::Result<()> {
        self.settle_row(name, envelope, usage, duration_ms, None)
    }

    /// [`RunStore::settle`] for a reply the run cannot accept: the row is never stored as done.
    pub fn settle_failed(
        &self,
        name: &str,
        envelope: &NativeReplyEnvelope,
        usage: Option<&StageUsage>,
        duration_ms: u64,
        reason: &str,
    ) -> anyhow::Result<()> {
        self.settle_row(name, envelope, usage, duration_ms, Some(reason))
    }

    fn settle_row(
        &self,
        name: &str,
        envelope: &NativeReplyEnvelope,
        usage: Option<&StageUsage>,
        duration_ms: u64,
        failure: Option<&str>,
    ) -> anyhow::Result<()> {
        let effects = self.try_update_journaled(|state, view, journal| {
            if Self::is_late(view, name, StageMachineEvent::Settled) {
                tracing::warn!(
                    stage = name,
                    "late reply dropped: the row was reset or skipped"
                );
                if let Some(used) = usage {
                    add_usage_to(state, view, name, used);
                }
                return Ok(Vec::new());
            }
            let effects = Self::advance_row(view, journal, name, StageMachineEvent::Settled)?;
            let row = view.stage_or_insert(name);
            row.reason = None;
            row.finished_at = Some(now());
            row.signals = envelope.signals.clone();
            if let Some(used) = usage {
                add_row_cost(row, used);
            }
            if let Some(stage) = state_stage(state, name) {
                apply_envelope(stage, envelope, usage, duration_ms);
            }
            let journaled = reply_assumptions(name, envelope);
            state.assumptions.extend(journaled.iter().cloned());
            view.assumptions.extend(journaled);
            let escalated = reply_escalations(name, envelope);
            state.escalations.extend(escalated.iter().cloned());
            view.escalations.extend(escalated);
            if let Some(reason) = failure {
                Self::end_row(
                    state,
                    view,
                    journal,
                    name,
                    StageMachineEvent::Failed,
                    reason,
                )?;
            }
            Ok(effects)
        })?;
        if effects.contains(&StageMachineEffect::RecordUsage) {
            aidp_gateway_sessions::pixellab_usage::record_run(&lock(&self.inner).state);
        }
        Ok(())
    }

    /// Journals the auto-answered questions of `stage` in the run state and the view.
    pub fn add_assumptions(&self, stage: &str, answers: Vec<Assumption>) -> anyhow::Result<()> {
        self.update(|state, view| {
            for mut answer in answers {
                answer.stage = stage.to_string();
                state.assumptions.push(answer.clone());
                view.assumptions.push(answer);
            }
        })
    }

    /// Fails a row with the reason a human will read.
    pub fn fail(&self, name: &str, reason: &str) -> anyhow::Result<()> {
        self.settle_without_reply(name, StageMachineEvent::Failed, reason)
    }

    /// Marks a row cancelled, keeping the stage state `cancel` like a failed one.
    pub fn cancel_row(&self, name: &str, reason: &str) -> anyhow::Result<()> {
        self.settle_without_reply(name, StageMachineEvent::Cancelled, reason)
    }

    fn settle_without_reply(
        &self,
        name: &str,
        event: StageMachineEvent,
        reason: &str,
    ) -> anyhow::Result<()> {
        self.try_update_journaled(|state, view, journal| {
            if Self::is_late(view, name, event) {
                tracing::warn!(
                    stage = name,
                    ?event,
                    "late outcome dropped: the row was reset or skipped"
                );
                return Ok(());
            }
            Self::end_row(state, view, journal, name, event, reason)
        })
    }

    fn end_row(
        state: &mut RunState,
        view: &mut NativeRunView,
        journal: &mut Vec<RunJournalEntry>,
        name: &str,
        event: StageMachineEvent,
        reason: &str,
    ) -> anyhow::Result<()> {
        Self::advance_row(view, journal, name, event)?;
        let row = view.stage_or_insert(name);
        row.reason = Some(reason.to_string());
        row.finished_at = Some(now());
        if let Some(stage) = state_stage(state, name) {
            stage.status = StageStatus::Cancel;
            stage.finished_at = Some(now());
        }
        Ok(())
    }

    /// Skips a stage whose condition is false or whose dependency failed.
    pub fn skip(&self, name: &str, reason: &str) -> anyhow::Result<()> {
        self.try_update_journaled(|state, view, journal| {
            Self::skip_row(state, view, journal, name, reason)
        })
    }

    /// Skips `names` and resumes the paused run, in one transaction: a refusal changes nothing.
    pub fn skip_and_resume(&self, names: &[String], reason: &str) -> anyhow::Result<()> {
        self.transition_with(RunMachineEvent::Resumed, None, |state, view, journal| {
            names
                .iter()
                .try_for_each(|name| Self::skip_row(state, view, journal, name, reason))
        })
    }

    fn skip_row(
        state: &mut RunState,
        view: &mut NativeRunView,
        journal: &mut Vec<RunJournalEntry>,
        name: &str,
        reason: &str,
    ) -> anyhow::Result<()> {
        Self::advance_row(view, journal, name, StageMachineEvent::Skipped)?;
        let row = view.stage_or_insert(name);
        row.reason = Some(reason.to_string());
        row.finished_at = Some(now());
        if state.stages.iter().any(|stage| stage.name == name) {
            run::mark_stage_skipped(state, name)?;
        }
        Ok(())
    }

    /// Marks a loop container done without a session: its body already ran.
    pub fn complete_container(&self, name: &str) -> anyhow::Result<()> {
        self.try_update_journaled(|state, view, journal| {
            Self::advance_row(view, journal, name, StageMachineEvent::Completed)?;
            view.stage_or_insert(name).finished_at = Some(now());
            if state.stages.iter().any(|stage| stage.name == name) {
                run::mark_stage_complete(state, name)?;
            }
            Ok(())
        })
    }

    /// Puts rows back to pending, for the next iteration of a loop or a retry.
    pub fn reset(&self, names: &[String]) -> anyhow::Result<()> {
        self.try_update_journaled(|state, view, journal| {
            Self::reset_rows(state, view, journal, names)
        })
    }

    /// Puts `names` back to pending and resumes the paused run, in one transaction.
    pub fn reset_and_resume(&self, names: &[String]) -> anyhow::Result<()> {
        self.transition_with(RunMachineEvent::Resumed, None, |state, view, journal| {
            Self::reset_rows(state, view, journal, names)
        })
    }

    /// Like [`Self::reset_and_resume`], and forgets the gate approvals and loop counts of `stages`.
    pub fn restart_and_resume(&self, rows: &[String], stages: &[String]) -> anyhow::Result<()> {
        self.transition_with(RunMachineEvent::Resumed, None, |state, view, journal| {
            Self::reset_rows(state, view, journal, rows)?;
            state.gates.retain(|gate| {
                gate.decision != GateDecisionKind::Approve || !stages.contains(&gate.after_stage)
            });
            state
                .loops
                .retain(|container, _| !stages.contains(container));
            Ok(())
        })
    }

    fn reset_rows(
        state: &mut RunState,
        view: &mut NativeRunView,
        journal: &mut Vec<RunJournalEntry>,
        names: &[String],
    ) -> anyhow::Result<()> {
        for name in names {
            if view.stage(name).is_some() {
                Self::advance_row(view, journal, name, StageMachineEvent::Reset)?;
                let row = view.stage_or_insert(name);
                row.reason = None;
                row.finished_at = None;
                row.signals = None;
            }
            if let Some(stage) = state_stage(state, name) {
                stage.status = StageStatus::Pending;
                stage.finished_at = None;
            }
        }
        Ok(())
    }

    pub fn signals(&self, name: &str) -> Option<Value> {
        lock(&self.inner)
            .view
            .stage(name)
            .and_then(|row| row.signals.clone())
    }

    /// Replaces the signals of the loop's `source` with those of its body `producer`, once per
    /// iteration and in one transaction: a resume never overwrites a `source` that ran again.
    pub fn refresh_source_signals(
        &self,
        container: &str,
        producer: &str,
        source: &str,
    ) -> anyhow::Result<()> {
        self.update(|state, view| {
            let signals = view.stage(producer).and_then(|row| row.signals.clone());
            view.stage_or_insert(source).signals = signals;
            state
                .loops
                .entry(container.to_string())
                .or_default()
                .refresh_pending = false;
        })
    }

    /// True when the counted iteration has not refreshed its source's signals yet.
    pub fn loop_refresh_pending(&self, container: &str) -> bool {
        lock(&self.inner)
            .state
            .loops
            .get(container)
            .is_some_and(|state| state.refresh_pending)
    }

    pub fn loop_iteration(&self, container: &str) -> u32 {
        lock(&self.inner)
            .state
            .loops
            .get(container)
            .map(|state| state.iter)
            .unwrap_or(0)
    }

    /// Counts a new iteration and puts its `rows` back to pending, in one transaction.
    pub fn set_loop_iteration(
        &self,
        container: &str,
        iteration: u32,
        rows: &[String],
    ) -> anyhow::Result<()> {
        self.try_update_journaled(|state, view, journal| {
            let counted = state.loops.entry(container.to_string()).or_default();
            counted.iter = iteration;
            counted.refresh_pending = true;
            Self::reset_rows(state, view, journal, rows)
        })
    }

    /// Records a gate as waiting for a human.
    pub fn wait_for_gate(&self, stage: &str) -> anyhow::Result<()> {
        self.transition_with(
            RunMachineEvent::GateReached,
            Some(stage.to_string()),
            |state, view, _| {
                run::apply_resume(state, None, &[], Some(stage.to_string()), None, &now());
                view.pending_gate = Some(stage.to_string());
                Ok(())
            },
        )
    }

    /// Records a gate as approved and clears the pending one.
    pub fn approve_gate(&self, stage: &str) -> anyhow::Result<()> {
        self.update(|state, view| mark_approved(state, view, stage))
    }

    /// Approves the gate and sets the run running, in one transaction: a refusal changes nothing.
    pub fn approve_and_resume(&self, stage: &str) -> anyhow::Result<()> {
        self.transition_with(RunMachineEvent::GateApproved, None, |state, view, _| {
            mark_approved(state, view, stage);
            Ok(())
        })
    }

    pub fn is_gate_approved(&self, stage: &str) -> bool {
        run::approved_gates(&lock(&self.inner).state)
            .iter()
            .any(|approved| approved == stage)
    }

    /// Records a composite as crossed, so the next compilation goes through it.
    pub fn cross_boundary(&self, composite: &str) -> anyhow::Result<()> {
        self.update(|state, _| {
            run::apply_resume(state, None, &[], None, Some(composite.to_string()), &now());
        })
    }

    /// Stores the schedule of a plan-driven stage, keeping outcomes already recorded.
    pub fn record_schedule(&self, schedule: ScheduleState) -> anyhow::Result<()> {
        self.update(|state, _| run::merge_plan_schedules(state, vec![schedule]))
    }

    /// Sets the outcome of one plan task in the stage schedule.
    pub fn mark_task(
        &self,
        stage: &str,
        task_id: &str,
        status: TaskStatus,
        tokens: Option<u64>,
    ) -> anyhow::Result<()> {
        self.update(|state, _| {
            let task = state
                .plan_schedules
                .get_mut(stage)
                .and_then(|schedule| schedule.tasks.iter_mut().find(|task| task.id == task_id));
            if let Some(task) = task {
                task.status = status;
                task.tokens_used = tokens;
            }
        })
    }

    /// Adds the usage of an extra session to a stage, e.g. a plan task or a repair.
    pub fn add_usage(&self, stage: &str, usage: &StageUsage) -> anyhow::Result<()> {
        self.update(|state, view| add_usage_to(state, view, stage, usage))
    }

    /// Rolls the per-stage usage up into the run cost, as the stored run state carries it.
    /// The price table is read before the update transaction opens, never inside it.
    pub fn finish_cost(&self) -> anyhow::Result<()> {
        self.finish_cost_with(&PriceTable::from_env_or_embedded())
    }

    /// [`Self::finish_cost`] with an already loaded price table.
    pub fn finish_cost_with(&self, prices: &PriceTable) -> anyhow::Result<()> {
        self.update(|state, _| {
            state.cost = Some(rollup_cost(state, prices));
        })
    }

    /// Puts running rows back to pending for a restart, or fails a row interrupted a second time.
    /// Returns the rows that will run again.
    pub fn prepare_resume(&self) -> anyhow::Result<Vec<String>> {
        self.try_update_journaled(|state, view, journal| {
            let mut again = Vec::new();
            let running: Vec<String> = view
                .stages
                .iter()
                .filter(|row| row.status == NativeStageStatus::Running)
                .map(|row| row.name.clone())
                .collect();
            for name in running {
                let effects =
                    Self::advance_row(view, journal, &name, StageMachineEvent::DaemonRestarted)?;
                if effects.contains(&StageMachineEffect::RunAgain) {
                    if let Some(stage) = state_stage(state, &name) {
                        stage.status = StageStatus::Pending;
                    }
                    again.push(name);
                    continue;
                }
                let row = view.stage_or_insert(&name);
                row.reason = Some(NativeReason::InterruptedTwice.to_string());
                row.finished_at = Some(now());
                if let Some(stage) = state_stage(state, &name) {
                    stage.status = StageStatus::Cancel;
                }
            }
            Ok(again)
        })
    }
}

fn mark_approved(state: &mut RunState, view: &mut NativeRunView, stage: &str) {
    run::apply_resume(state, None, &[stage.to_string()], None, None, &now());
    if view.pending_gate.as_deref() == Some(stage) {
        view.pending_gate = None;
    }
}

/// An unpriced session leaves the row cost as it was, unknown included.
fn add_row_cost(row: &mut NativeStageView, usage: &StageUsage) {
    if let Some(cost) = usage.cost_usd {
        row.cost_usd = Some(row.cost_usd.unwrap_or(0.0) + cost);
    }
}

fn add_usage_to(state: &mut RunState, view: &mut NativeRunView, stage: &str, usage: &StageUsage) {
    if let Some(row) = view.stages.iter_mut().find(|row| row.name == stage) {
        add_row_cost(row, usage);
    }
    if let Some(found) = state_stage(state, stage) {
        charge(found, usage);
    }
}

/// Counts one more session on a stage: its output tokens and its usage.
fn charge(stage: &mut aidp_core::models::run_state::StageState, used: &StageUsage) {
    stage.tokens_used = Some(stage.tokens_used.unwrap_or(0) + used.output);
    stage.usage = Some(merge_usage(stage.usage.take(), used));
}

fn apply_envelope(
    stage: &mut aidp_core::models::run_state::StageState,
    envelope: &NativeReplyEnvelope,
    usage: Option<&StageUsage>,
    duration_ms: u64,
) {
    let succeeded = envelope.status.kind().is_success();
    stage.status = if succeeded {
        StageStatus::Success
    } else {
        StageStatus::Cancel
    };
    stage.finished_at = Some(now());
    stage.duration_ms = Some(stage.duration_ms.unwrap_or(0) + duration_ms);
    for (name, path) in &envelope.outputs {
        stage.outputs.insert(name.clone(), PathBuf::from(path));
    }
    let summary = envelope.summary.trim();
    if !summary.is_empty() {
        stage.summary = Some(summary.to_string());
    }
    if !envelope.follow_ups.is_empty() {
        stage.follow_ups = envelope.follow_ups.clone();
    }
    if let Some(used) = usage {
        charge(stage, used);
    }
}

pub(super) fn merge_usage(previous: Option<StageUsage>, added: &StageUsage) -> StageUsage {
    let Some(mut total) = previous else {
        return added.clone();
    };
    if total.model.is_none() {
        total.model = added.model.clone();
    }
    if total.pricing_version.is_none() {
        total.pricing_version = added.pricing_version.clone();
    }
    total.add(added);
    total.cost_usd = match (total.cost_usd, added.cost_usd) {
        (None, None) => None,
        (left, right) => Some(left.unwrap_or(0.0) + right.unwrap_or(0.0)),
    };
    total
}

fn rollup_cost(state: &RunState, prices: &PriceTable) -> RunCost {
    let mut by_model: BTreeMap<String, StageUsage> = BTreeMap::new();
    let mut total_usd: Option<f64> = None;
    let mut tokens_billable = 0;
    for usage in state.stages.iter().filter_map(|stage| stage.usage.as_ref()) {
        tokens_billable += usage.billable();
        if let Some(cost) = usage.cost_usd {
            total_usd = Some(total_usd.unwrap_or(0.0) + cost);
        }
        let model = usage
            .model
            .clone()
            .unwrap_or_else(|| UNKNOWN_MODEL.to_string());
        let merged = merge_usage(by_model.remove(&model), usage);
        by_model.insert(model, merged);
    }
    RunCost {
        total_usd,
        tokens_billable,
        pricing_version: Some(prices.pricing_version().to_string()),
        captured_at: now(),
        by_model,
    }
}

#[cfg(test)]
#[path = "../../tests/unit/run_store_tests.rs"]
mod tests;

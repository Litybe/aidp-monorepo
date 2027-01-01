//! The ticket-autopilot dispatcher: turns `todo`/`queued` tickets of the ticket database into sessions.
//! It only ever cancels its own queue entry and leaves the per-project limit to `start()`.

use crate::health::{self, SweptWorktree, WorktreeRemoveFailure, WorktreeSweepReport};
use crate::models::budget_explainer::BudgetExplainer;
use crate::models::budget_reserves::BudgetReserves;
use crate::models::constants::subscription_quotas::EVENT_USAGE_QUOTAS_UPDATED;
use crate::models::dispatch_error_report::DispatchErrorReport;
use crate::models::dispatch_report::DispatchReport;
use crate::models::dispatcher_resumed_event::DispatcherResumedEvent;
use crate::models::dispatcher_state_report::DispatcherStateReport;
use crate::models::dispatcher_waiting_event::DispatcherWaitingEvent;
use crate::models::enums::release_rule::ReleaseRule;
use crate::models::enums::tick_scope::TickScope;
use crate::models::enums::PrClassification;
use crate::models::inbox_changed_event::InboxChangedEvent;
use crate::models::live_rate_limit::LiveRateLimit;
use crate::models::live_window::LiveWindow;
use crate::models::plan_preview::PlanPreview;
use crate::models::quotas_updated_event::QuotasUpdatedEvent;
use crate::models::ticket_reviewed_event::TicketReviewedEvent;
use crate::models::unplanned_report::UnplannedReport;
use crate::models::worktree_removed_event::WorktreeRemovedEvent;
use crate::models::{ActionBody, AdoptResponse, DispatcherPausedChangedEvent, TicketStartedEvent};
use crate::pr_actions::EVENT_MERGED as EVENT_PR_MERGED;
use aidp_core::clock::{Clock, SystemClock};
use aidp_core::domain_error::DomainError;
use aidp_core::models::constants::git::ORIGIN_REMOTE;
use aidp_core::models::constants::run_inputs::{INPUT_FEATURE, INPUT_PROMPT, INPUT_TRACK};
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::process_runner::ProcessRunner;
use aidp_core::tool_client::ToolClient;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::constants::bus_events::{
    SESSION_ANSWERED_EVENT, SESSION_QUESTION_EVENT, WORKTREE_REMOVE_FAILED_EVENT,
};
use aidp_gateway_base::models::constants::ticket_flow::FLOW_SESSION_PREFIX;
use aidp_gateway_base::models::constants::ticket_force::EVENT_TICKET_STATUS;
use aidp_gateway_base::models::enums::flow_engine_error::FlowEngineError;
use aidp_gateway_base::models::enums::launched_run::LaunchedRun;
use aidp_gateway_base::models::enums::{
    flow_ticket_reason::FlowTicketReason, origin_kind::OriginKind, session_status::SessionStatus,
};
use aidp_gateway_base::models::native_run_view::NativeRunView;
use aidp_gateway_base::models::ticket_status_event::TicketStatusEvent;
use aidp_gateway_base::models::{
    launch::Launch, origin::Origin, start_request::StartRequest, worktree_refused::WorktreeRefused,
};
use aidp_gateway_base::time::{now_iso, now_ms};
use aidp_gateway_flows::flows::events::FIELD_KEY;
use aidp_gateway_flows::flows::FlowEngine;
use aidp_gateway_flows::prs::TICKET_BRANCH_PREFIXES;
use aidp_gateway_runs::launcher::RunLauncher;
use aidp_gateway_runs::native_runs::dispatch::autonomous_env;
use aidp_gateway_sessions::models::multi_budget_evaluation::MultiBudgetEvaluation;
use aidp_gateway_sessions::multi_budget::{to_budget_state, to_rate_snapshot};
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::{SessionManager, EVENT_RATE_LIMIT, EVENT_SESSION_ENDED};
use aidp_gateway_sessions::worktrees;
use aidp_integrations::models::constants::branch::{FEATURE_BRANCH_PREFIX, FIX_BRANCH_PREFIX};
use aidp_integrations::models::pr_head::PrHead;
use aidp_integrations::pr::PrState as GhPrState;
use aidp_tickets::budget;
use aidp_tickets::dispatcher_state::{
    self, BudgetState, DispatcherState, LastPlan, RunningEntry, SkippedEntry, SlotsState,
};
use aidp_tickets::ledger;
use aidp_tickets::lifecycle;
use aidp_tickets::model::{self, Actor, IssueType, Status};
use aidp_tickets::models::enums::dispatcher_mode::DispatcherMode;
use aidp_tickets::models::enums::verdict_kind::VerdictKind;
use aidp_tickets::models::enums::{
    blocked_reason::BlockedReason, dispatcher_launch::DispatcherLaunch,
};
use aidp_tickets::models::event::Event;
use aidp_tickets::models::list_filter::ListFilter;
use aidp_tickets::models::plan_inputs::PlanInputs;
use aidp_tickets::plan;
use aidp_tickets::plan::ISSUE_INPUT as INPUT_ISSUE;
use aidp_tickets::store::{or_warn, TicketStore};
use aidp_util::ascii_json::write_ascii_json;
use aidp_util::names::PR_FILE;
use aidp_util::paths::non_empty;
use aidp_util::sync::{lock, try_lock};
use aidp_util::time::{iso_of_millis, millis_of};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration as StdDuration;
use tracing::{error, info, warn};

use crate::models::constants::legacy_archive::META_DISPATCHER_STATE;
use crate::models::constants::ticket_text::EVENT_DISPATCHER_TICK;
use aidp_tickets::models::constants::state_keys::LEGACY_DISPATCHER_FILE as LEGACY_DISPATCHER_STATE_FILE;

const LAUNCH_DIR: &str = "launch";
const INPUTS_FILE_SUFFIX: &str = ".inputs.json";
const SUBSCRIPTION_QUOTA_SECS: u64 = 60;
const DEFAULT_TICK_SECONDS: u64 = 60;
const TICK_REASON_TIMER: &str = "timer";
const TICK_REASON_SESSION_ENDED: &str = "session-ended";
const TICK_REASON_QUOTA_UPDATED: &str = "quota-updated";
const DISPATCH_REASON: &str = "dispatch";
const FORCED_OVER_PAUSE_REASON: &str = "forced-over-pause";
const GATE_TIMEOUT_REASON: &str = "gate-timeout";
const EVENT_DISPATCHER_PAUSED_CHANGED: &str = "dispatcher.paused_changed";
const SWEEP_INTERVAL_SECS: u64 = 1800;
const HIDDEN_DIR_PREFIX: char = '.';
const GENERATED_DIR_PREFIX: char = '_';
const WORKTREE_MISSING_ATTEMPTS: u32 = 0;
const WORKTREE_SALVAGE_ATTEMPTS: u32 = 1;
const PR_DIR: &str = "pr";
const NUMBER_KEY: &str = "number";
const STAGE_TICK_MARKER: &str = "stage `";
const STAGE_TICK_END: char = '`';
const STAGE_COLON_MARKER: &str = "stage:";
const FIELD_TYPE: &str = "type";
const FIELD_DATA: &str = "data";
const FIELD_SESSION_ID: &str = "sessionId";

/// Emits `ticket.status` on the bus from the typed payload.
fn emit_ticket_status(bus: &Bus, key: &str, status: &str) {
    match serde_json::to_value(TicketStatusEvent { key, status }) {
        Ok(payload) => {
            bus.emit(EVENT_TICKET_STATUS, payload);
        }
        Err(e) => error!("cannot serialize ticket.status for {key}: {e}"),
    }
}

/// Whether the persisted verdict stops every launch.
fn holds_launches(verdict: Option<VerdictKind>) -> bool {
    matches!(verdict, Some(VerdictKind::Wait | VerdictKind::Paused))
}

/// A finished ticket (`done`, `cancelled`, or `blocked: pr-closed`) frees its worktree.
fn releasable(status: Status, blocked_reason: Option<&str>) -> bool {
    matches!(status, Status::Done | Status::Cancelled)
        || (status == Status::Blocked && BlockedReason::PrClosed.is(blocked_reason))
}

/// Shows on `state` whether the config pauses the dispatcher.
fn apply_pause(state: &mut DispatcherState, paused: bool) {
    state.paused = paused;
    state.mode = Some(if paused {
        DispatcherMode::Paused
    } else {
        DispatcherMode::Normal
    });
}

/// The feature branch a ticket's session works on.
fn feature_branch(key: &str) -> String {
    worktrees::branch_for(key)
}

/// The branch a ticket's flow works on: `fix/` for a bug, `feat/` otherwise.
fn branch_for_ticket(issue_type: IssueType, key: &str) -> String {
    let prefix = if issue_type == IssueType::Bug {
        FIX_BRANCH_PREFIX
    } else {
        FEATURE_BRANCH_PREFIX
    };
    format!("{prefix}{key}")
}

/// The legacy `dispatcher.json` of the vault's state directory, read once to seed the database.
fn legacy_state_path(vault_root: &Path) -> PathBuf {
    aidp_tickets::state_access::state_dir(vault_root)
        .unwrap_or_default()
        .join(LEGACY_DISPATCHER_STATE_FILE)
}

/// The persisted dispatcher state: the `meta` row, else the legacy file.
fn load_state(vault_root: &Path) -> DispatcherState {
    or_warn(aidp_tickets::state_access::load_document(
        vault_root,
        META_DISPATCHER_STATE,
    ))
    .unwrap_or_else(|| {
        aidp_gateway_base::store::read_json(
            &legacy_state_path(vault_root),
            DispatcherState::default(),
        )
    })
}

/// The tickets in progress, read once per tick and shared by the probe and the plan.
fn list_in_progress(store: &TicketStore) -> Vec<aidp_tickets::model::Ticket> {
    or_warn(store.list(&ListFilter {
        status: vec![Status::InProgress],
        ..ListFilter::default()
    }))
}

/// The state without the fields that change on every tick, as the text compared before a write.
fn persisted_form(state: &DispatcherState) -> Option<String> {
    let mut stable = state.clone();
    stable.last_tick_at = String::new();
    stable.last_reason = String::new();
    serde_json::to_string(&stable).ok()
}

/// The `mode` a tick reports when another tick already holds the tick lock:
/// it returns at once, touching neither the store nor the persisted state.
const BUSY_MODE: &str = DispatcherMode::Busy.as_str();

/// The report of a tick skipped because another one holds the tick lock.
fn busy_report(reason: &str) -> Value {
    idle_report(BUSY_MODE, reason)
}

/// The report of a tick that did nothing in `mode`.
fn idle_report(mode: &str, reason: &str) -> Value {
    report_value(DispatchReport {
        mode: Some(mode.to_string()),
        last_reason: Some(reason.to_string()),
        ..DispatchReport::default()
    })
}

/// The JSON of a typed report or payload; `null` if it cannot be serialised, which these cannot.
fn report_value(report: impl serde::Serialize) -> Value {
    serde_json::to_value(report).unwrap_or_default()
}

/// How the dispatcher reaches git and waits between delete attempts.
/// Tests inject a scripted runner and a sleeper that returns at once.
pub(crate) struct WorktreeOps {
    runner: Arc<dyn ProcessRunner>,
    sleeper: Arc<dyn Fn(StdDuration) + Send + Sync>,
}

impl WorktreeOps {
    /// Real git processes and a real sleep.
    pub(crate) fn system() -> Self {
        WorktreeOps {
            runner: aidp_core::host_runner::current(),
            sleeper: Arc::new(thread::sleep),
        }
    }
}

/// Whether a session at `cwd` works where the test lane does: the test checkout of the project,
/// else its main checkout. An unknown project counts as occupied.
fn in_test_checkout(project: Option<&aidp_gateway_sessions::projects::Project>, cwd: &str) -> bool {
    project.is_none_or(|p| plan::is_main_checkout(cwd, p.checkout_path()))
}

/// The cap warning of a manual start over the per-project worktree cap, `None` when it fits.
fn manual_cap_warning(
    holders: &[String],
    max: usize,
    key: &str,
    bug_keys: &HashSet<String>,
) -> Option<String> {
    // The cap is per lane: only the holders of the ticket's own lane count.
    let holders = &plan::lane_holders(holders, bug_keys, bug_keys.contains(key));
    let has_own = holders.iter().any(|holder| holder == key);
    match plan::cap_verdict(holders, max, has_own) {
        plan::CapVerdict::Allow => None,
        plan::CapVerdict::Cap(keys) => Some(dispatcher_state::worktree_cap_warning(max, &keys)),
    }
}

/// Manual starts bypass the worktree cap; the returned map holds the warning per ticket key.
fn exempt_manual_starts(
    candidates: &[aidp_tickets::model::Ticket],
    holders: &mut HashMap<String, Vec<String>>,
    max: usize,
    bug_keys: &HashSet<String>,
) -> HashMap<String, String> {
    let mut warnings = HashMap::new();
    for ticket in candidates
        .iter()
        .filter(|ticket| ticket.autopilot.manual_priority == Some(true))
    {
        let service_holders = holders.entry(ticket.service.clone()).or_default();
        if let Some(warning) = manual_cap_warning(service_holders, max, &ticket.key, bug_keys) {
            warnings.insert(ticket.key.clone(), warning);
            service_holders.push(ticket.key.clone());
        }
    }
    warnings
}

/// A session the dispatcher started during one tick.
struct LaunchedSession {
    key: String,
    session_id: String,
    service: String,
}

/// What deleting a ticket's worktree did.
enum WorktreeRemoval {
    Absent,
    Removed(Option<String>),
    Failed(WorktreeRemoveFailure),
}

/// The health entry describing why `path` could not be deleted.
fn remove_failure(path: &Path, key: &str, error: &worktrees::RemoveError) -> WorktreeRemoveFailure {
    let attempts = match error {
        worktrees::RemoveError::Locked { attempts, .. } => *attempts,
        worktrees::RemoveError::Git(_)
        | worktrees::RemoveError::InvalidKey(_)
        | worktrees::RemoveError::Dirty { .. }
        | worktrees::RemoveError::Stale { .. } => WORKTREE_SALVAGE_ATTEMPTS,
    };
    WorktreeRemoveFailure {
        key: key.to_string(),
        path: path.to_string_lossy().to_string(),
        error: error.to_string(),
        attempts,
    }
}

/// Visible child directories of `dir`, as `(name, path)`; dot and underscore names are skipped.
fn visible_subdirs(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            (!name.starts_with(HIDDEN_DIR_PREFIX) && !name.starts_with(GENERATED_DIR_PREFIX))
                .then(|| (name, entry.path()))
        })
        .collect()
}

/// Every `<worktrees root>/<repo>/<KEY>/.worktree` on disk, as `(repo, key, path)`.
fn worktree_dirs(vault_root: &Path) -> Vec<(String, String, PathBuf)> {
    let mut found = Vec::new();
    for (repo, repo_dir) in visible_subdirs(&aidp_core::vault::worktrees_root(vault_root)) {
        for (key, key_dir) in visible_subdirs(&repo_dir) {
            let path = key_dir.join(worktrees::WORKTREE_DIR);
            if path.is_dir() {
                found.push((repo.clone(), key, path));
            }
        }
    }
    found
}

/// A forced start: its outcome, the session it started and its worktree-cap warning.
struct ForcedLaunch {
    outcome: LaunchAttemptOutcome,
    session: Option<LaunchedSession>,
    warning: Option<String>,
}

impl ForcedLaunch {
    /// A forced start that ended before any session was started.
    fn without_session(outcome: LaunchAttemptOutcome) -> Self {
        ForcedLaunch {
            outcome,
            session: None,
            warning: None,
        }
    }
}

/// What [`Dispatcher::build_plan`] computed for one tick.
struct BuiltPlan {
    dispatch_plan: plan::DispatchPlan,
    running: Vec<RunningEntry>,
    updated_at: HashMap<String, DateTime<Utc>>,
    rich_verdict: budget::Verdict,
    budget_state: BudgetState,
    manual_warnings: HashMap<String, String>,
}

/// The `StartRequest` of one dispatcher launch: always inside the ticket's own worktree.
fn dispatcher_start_request(
    project_id: &str,
    launch: &plan::Launch,
    summary: &str,
    inputs_path: &Path,
    cfg: &aidp_tickets::config::DispatcherConfig,
) -> StartRequest {
    StartRequest {
        project_id: project_id.to_string(),
        template_id: Some(launch.template.clone()),
        target: Some(launch.key.clone()),
        inputs_file: Some(inputs_path.to_string_lossy().to_string()),
        permission_mode: Some(cfg.permission_mode.clone()),
        model: Some(cfg.model.clone()),
        auto_close: Some(true),
        origin: Some(Origin {
            kind: OriginKind::Dispatcher.as_str().to_string(),
            r#ref: Some(launch.key.clone()),
            label: Some(summary.to_string()),
        }),
        auto_approve_gates: Some(cfg.auto_approve_gates.clone()),
        worktree: Some(launch.key.clone()),
        env: autonomous_env(),
        ..Default::default()
    }
}

/// Writes the inputs file of a launch and returns its path.
fn write_launch_inputs(
    store: &TicketStore,
    l: &plan::Launch,
    body: &str,
) -> Result<PathBuf, LaunchAttemptOutcome> {
    let inputs_value = match &l.demand {
        plan::Demand::Issue { number } => {
            json!({ INPUT_ISSUE: number.to_string(), INPUT_TRACK: l.track.as_str() })
        }
        plan::Demand::Prompt { feature, .. } => {
            json!({ INPUT_PROMPT: body, INPUT_FEATURE: feature, INPUT_TRACK: l.track.as_str() })
        }
    };
    let inputs_path = legacy_state_path(store.vault_root())
        .with_file_name(LAUNCH_DIR)
        .join(format!("{}{INPUTS_FILE_SUFFIX}", l.key));
    if let Err(e) = write_ascii_json(&inputs_path, &inputs_value) {
        error!("cannot write inputs file for {}: {e}", l.key);
        return Err(skipped(
            aidp_tickets::models::enums::launch_failure::LaunchFailure::InputsFileFailed,
        ));
    }
    Ok(inputs_path)
}

/// The outcome of a `start()` that failed: a branch held elsewhere is its own skip reason.
fn start_failure_outcome(error: &anyhow::Error) -> LaunchAttemptOutcome {
    match error.downcast_ref::<WorktreeRefused>() {
        Some(refused) if refused.slug == plan::SKIP_BRANCH_CHECKED_OUT_ELSEWHERE => {
            skipped_with_detail(
                plan::SKIP_BRANCH_CHECKED_OUT_ELSEWHERE,
                refused.detail.clone(),
            )
        }
        _ => LaunchAttemptOutcome::Skipped {
            reason: aidp_tickets::models::enums::launch_failure::LaunchFailure::StartFailed.into(),
            detail: Some(error.to_string()),
        },
    }
}

/// True while a native run has not reached a final status.
fn is_live_native(status: RunStatus) -> bool {
    native_outcome(status).is_none()
}

/// The ticket outcome of a final native run status, `None` while it is still live.
fn native_outcome(status: RunStatus) -> Option<lifecycle::SessionOutcome> {
    match status {
        RunStatus::Done => Some(lifecycle::SessionOutcome::Done),
        RunStatus::Failed => Some(lifecycle::SessionOutcome::Failed {
            rate_limited: false,
        }),
        RunStatus::Cancelled => Some(lifecycle::SessionOutcome::Cancelled),
        RunStatus::Pending | RunStatus::Running | RunStatus::WaitingGate | RunStatus::Paused => {
            None
        }
    }
}

/// The references to try, in order, to find the PR of ticket `key`.
/// A flow-owned ticket tries its recorded PR number first, then `feat/<key>`, then `fix/<key>`.
fn merge_probe_references(key: &str, recorded: Option<u64>, flow_owned: bool) -> Vec<String> {
    let recorded_first = recorded
        .filter(|_| flow_owned)
        .map(|number| number.to_string());
    recorded_first
        .into_iter()
        .chain(
            TICKET_BRANCH_PREFIXES
                .iter()
                .map(|prefix| format!("{prefix}{key}")),
        )
        .collect()
}

/// The first PR view `lookup` finds for `references`.
fn first_pr_view(references: &[String], lookup: impl Fn(&str) -> Option<Value>) -> Option<Value> {
    references.iter().find_map(|reference| lookup(reference))
}

/// The final PR state a `gh pr view` JSON reports, `None` while it is still open.
fn final_pr_state(view: &Value) -> Option<aidp_tickets::models::enums::pr_state::PrState> {
    let state = view
        .get("state")
        .and_then(|state| serde_json::from_value::<GhPrState>(state.clone()).ok())?;
    state
        .ticket_state()
        .filter(|state| *state != aidp_tickets::models::enums::pr_state::PrState::Open)
}

/// The resident dispatcher.
pub struct Dispatcher {
    /// The persisted form of the last state written, so an unchanged state is not written again.
    last_written_state: Mutex<Option<String>>,
    /// Serializes `set_paused` so its config write never holds the `state` mutex the HTTP readers take.
    pause_lock: Mutex<()>,
    /// Vault root from `aidp_core::vault::resolve_global`; `None` when no vault is configured.
    /// Every tick then no-ops after a one-time warning.
    vault_root: Option<PathBuf>,
    sessions: Arc<SessionManager>,
    /// Routes launches to native runs; `None` keeps every launch a legacy session.
    launcher: Option<Arc<RunLauncher>>,
    /// Engine that runs the delivery flow when `dispatcher.launch` is `flow`.
    flows: Mutex<Option<Arc<FlowEngine>>>,
    pub(crate) projects: Arc<Projects>,
    pub(crate) bus: Arc<Bus>,
    /// The last tick's (or the last restart's) `.state/dispatcher.json`,
    /// mirrored in memory so `state_json()` never re-reads disk.
    state: Mutex<DispatcherState>,
    skill_root: Option<PathBuf>,
    /// Epoch millis of the last merge probe pass, `None` before
    /// the first one this process has run.
    last_sync: Mutex<Option<i64>>,
    /// `(built_at_ms, catalog)`, refreshed at most every
    /// `caches.template_catalog_refresh_ms` — see [`Dispatcher::catalog`].
    catalog_cache: Mutex<Option<(i64, plan::TemplateCatalog)>>,
    /// Serializes `tick_inner`: the timer thread, the bus subscriber and any
    /// HTTP thread may all tick, but only one may run the body at a time.
    tick_lock: Mutex<()>,
    /// Fires the "no vault configured" warning exactly once.
    warned_no_vault: AtomicBool,
    /// The last reason `config.yaml` or `routing.yaml` could not be read; logged once per change.
    config_error: Mutex<Option<String>>,
    /// Consumed by the first non-paused tick: gates the restart/orphan sweep
    /// so it runs exactly once per process lifetime.
    first_tick: AtomicBool,
    /// Git runner and sleeper behind every worktree creation check and deletion.
    worktree_ops: WorktreeOps,
}

/// What [`Dispatcher::resolve_bus_event`] resolves a bus event's `sessionId` into.
/// It carries the open store, the ticket with its body, its key and the session record.
struct ResolvedBusEvent {
    store: TicketStore,
    key: String,
    rec: aidp_gateway_base::models::session_record::SessionRecord,
}

/// The ticket key of a session started by the dispatcher, `None` for any other origin.
/// A session without the dispatcher origin kind or a ticket key is never adopted.
fn dispatcher_ticket_key(origin: &Origin) -> Option<&str> {
    if !origin.is(OriginKind::Dispatcher) {
        return None;
    }
    origin.r#ref.as_deref()
}

/// Journal-ready event for a dispatcher status transition, or `None` when the guard refuses it.
/// On refusal it logs to stderr and the caller must leave the ticket untouched: no save, no ledger entry.
fn guard_and_build_event(
    context: &str,
    key: &str,
    from: Status,
    to: Status,
    reason: String,
    session_id: Option<String>,
) -> Option<Event> {
    match model::guard(from, to, Actor::Dispatcher, false) {
        Ok(()) => Some(
            Event::new(key, Some(from), to, Actor::Dispatcher)
                .with_reason(reason)
                .with_session(session_id),
        ),
        Err(e) => {
            warn!("{context} {key}: {e}");
            None
        }
    }
}

const PAUSE_SECTION_KEY: &str = "dispatcher";
const PAUSE_LEAF_KEY: &str = "paused";

/// The report of a tick that did nothing because the configuration files do not parse.
fn invalid_config_report(reason: &str, error: &str) -> Value {
    report_value(DispatchReport {
        mode: Some(DispatcherMode::Paused.as_str().to_string()),
        last_reason: Some(reason.to_string()),
        config_error: Some(error.to_string()),
        ..DispatchReport::default()
    })
}

/// The existing `config.yaml` text with only `dispatcher.paused` changed, comments kept.
/// `None` when the file is missing, out of the patch's reach, or does not read back as asked.
fn patched_paused_text(path: &Path, paused: bool) -> Option<String> {
    let text = aidp_util::text::read_text_file(path).ok()?;
    let edit = crate::settings_yaml::LeafEdit {
        path: vec![PAUSE_SECTION_KEY.to_string(), PAUSE_LEAF_KEY.to_string()],
        value: Some(serde_yaml::Value::Bool(paused)),
    };
    let patched = crate::settings_yaml::patch_leaves(&text, &[edit])?;
    let read_back: serde_yaml::Value = serde_yaml::from_str(&patched).ok()?;
    (read_back
        .get(PAUSE_SECTION_KEY)?
        .get(PAUSE_LEAF_KEY)?
        .as_bool()?
        == paused)
        .then_some(patched)
}

/// Read `pr.json`, the first hit in the PR search order, with the lenient parser of the flows.
fn read_pr_json(path: &Path) -> Option<lifecycle::PrInfo> {
    let text = aidp_util::text::read_text_file(path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let artifact = aidp_gateway_flows::flows::facts::parse_artifact(&v);
    Some(lifecycle::PrInfo {
        url: artifact.url?,
        number: artifact.number,
        state: v
            .get("state")
            .and_then(Value::as_str)
            .and_then(aidp_tickets::models::enums::pr_state::PrState::from_wire),
    })
}

/// `outputs.pr_url` on the `pr` stage of the stored run state.
/// A prose convention only, so a miss is normal and never logged.
fn read_pr_url_from_run_state(run_dir: &Path) -> Option<lifecycle::PrInfo> {
    let state = aidp_gateway_sessions::runs::read_run_state(run_dir)?;
    let pr_stage = state.stages.iter().find(|stage| stage.name == "pr")?;
    let url = pr_stage
        .outputs
        .get("pr_url")?
        .to_string_lossy()
        .into_owned();
    Some(lifecycle::PrInfo {
        url,
        number: None,
        state: None,
    })
}

/// `changes::pr_for_branch`'s projected JSON (`number,title,state,url,...`)
/// into the domain's `PrInfo`.
fn json_value_to_pr_info(v: &Value) -> lifecycle::PrInfo {
    lifecycle::PrInfo {
        url: v
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        number: v.get(NUMBER_KEY).and_then(Value::as_u64),
        state: v
            .get("state")
            .and_then(Value::as_str)
            .and_then(aidp_tickets::models::enums::pr_state::PrState::from_wire),
    }
}

/// Fallback when no run has a pending gate: find a stage mention in the question text.
/// Returns `None` when nothing matches.
fn parse_stage_from_question_text(data: &Value) -> Option<String> {
    let questions = data.get("questions")?.as_array()?;
    for q in questions {
        let Some(text) = q.as_str() else { continue };
        if let Some(idx) = text.find(STAGE_TICK_MARKER) {
            let rest = &text[idx + STAGE_TICK_MARKER.len()..];
            if let Some(end) = rest.find(STAGE_TICK_END) {
                return Some(rest[..end].to_string());
            }
        }
        if let Some(idx) = text.find(STAGE_COLON_MARKER) {
            let rest = text[idx + STAGE_COLON_MARKER.len()..].trim_start();
            let token: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
            if !token.is_empty() {
                return Some(token);
            }
        }
    }
    None
}

/// The wire slug a skipped launch reports: a dispatcher, plan or slot-ceiling reason.
/// It is never re-derived; it is whatever the originating type already spells.
enum SkipReasonWire {
    Dispatcher(aidp_tickets::models::enums::launch_failure::LaunchFailure),
    Plan(plan::PlanSkipReason),
    Other(String),
}

impl fmt::Display for SkipReasonWire {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SkipReasonWire::Dispatcher(reason) => write!(f, "{reason}"),
            SkipReasonWire::Plan(reason) => write!(f, "{}", reason.as_str()),
            SkipReasonWire::Other(reason) => write!(f, "{reason}"),
        }
    }
}

impl From<aidp_tickets::models::enums::launch_failure::LaunchFailure> for SkipReasonWire {
    fn from(reason: aidp_tickets::models::enums::launch_failure::LaunchFailure) -> Self {
        SkipReasonWire::Dispatcher(reason)
    }
}

impl From<&plan::PlanSkipReason> for SkipReasonWire {
    fn from(reason: &plan::PlanSkipReason) -> Self {
        SkipReasonWire::Plan(reason.clone())
    }
}

impl From<String> for SkipReasonWire {
    fn from(reason: String) -> Self {
        SkipReasonWire::Other(reason)
    }
}

impl From<&str> for SkipReasonWire {
    fn from(reason: &str) -> Self {
        SkipReasonWire::Other(reason.to_string())
    }
}

/// The outcome of one [`aidp_tickets::plan::Launch`] execution attempt.
enum LaunchAttemptOutcome {
    Launched(String),
    Skipped {
        reason: SkipReasonWire,
        detail: Option<String>,
    },
}

/// A `Skipped` outcome carrying no extra detail beyond its reason.
fn skipped(reason: impl Into<SkipReasonWire>) -> LaunchAttemptOutcome {
    LaunchAttemptOutcome::Skipped {
        reason: reason.into(),
        detail: None,
    }
}

/// A `Skipped` outcome pairing a stable reason slug with a human-readable `detail`.
/// Callers match on `reason` without parsing prose.
fn skipped_with_detail(
    reason: impl Into<SkipReasonWire>,
    detail: impl Into<String>,
) -> LaunchAttemptOutcome {
    LaunchAttemptOutcome::Skipped {
        reason: reason.into(),
        detail: Some(detail.into()),
    }
}

/// The outcome of submitting a launch to `SessionManager::start`.
pub(crate) enum LaunchOutcome {
    Started(String),
    Requeued(String),
}

/// Reconcile a `SessionManager::start` outcome, withdrawing the dispatcher's own `Queued` entry.
/// `cancel` answers `false` when the entry stays: its session is followed, never launched again.
pub(crate) fn reconcile_launch<C: FnOnce(&str) -> bool>(
    launch: &Launch,
    cancel: C,
) -> LaunchOutcome {
    match launch {
        Launch::Started(rec) => LaunchOutcome::Started(rec.id.clone()),
        Launch::Queued(q) => {
            if cancel(&q.id) {
                LaunchOutcome::Requeued(q.id.clone())
            } else {
                LaunchOutcome::Started(q.id.clone())
            }
        }
    }
}

/// Adapt the rich `budget::Verdict` into the flat `plan::BudgetGate` that `plan::plan` consumes.
/// `plan::plan` already prefixes budget skips with `budget:`, so the detail stays short.
fn to_plan_verdict(v: &budget::Verdict, custom_why: Option<&str>) -> plan::BudgetGate {
    match v {
        budget::Verdict::Allow { max_launches, .. } => plan::BudgetGate {
            max_launches: *max_launches,
            reason: Some(format!("budget allows {max_launches} more launch(es)")),
        },
        budget::Verdict::Conservative { max_launches, why } => plan::BudgetGate {
            max_launches: *max_launches,
            reason: Some((*why).to_string()),
        },
        budget::Verdict::Wait {
            window,
            utilization,
            limit,
            ..
        } => {
            let reason = match custom_why {
                Some(text) => text.to_string(),
                None => {
                    let window_label = window.short_key();
                    format!(
                        "{window_label} window at {}% >= {}%",
                        (*utilization * 100.0).round(),
                        (*limit * 100.0).round()
                    )
                }
            };
            plan::BudgetGate {
                max_launches: 0,
                reason: Some(reason),
            }
        }
        budget::Verdict::Paused { why } => plan::BudgetGate {
            max_launches: 0,
            reason: Some(why.clone()),
        },
    }
}

impl Dispatcher {
    /// An empty `vault_root` means no vault is configured.
    /// Otherwise the last persisted `dispatcher.json` seeds `state_json()` after a restart.
    pub fn new(
        vault_root: PathBuf,
        sessions: Arc<SessionManager>,
        projects: Arc<Projects>,
        bus: Arc<Bus>,
    ) -> Arc<Self> {
        Self::build(vault_root, sessions, None, projects, bus)
    }

    /// Same as [`Dispatcher::new`], launching through `launcher` so a ticket starts a native run.
    pub fn new_with_launcher(
        vault_root: PathBuf,
        sessions: Arc<SessionManager>,
        launcher: Arc<RunLauncher>,
        projects: Arc<Projects>,
        bus: Arc<Bus>,
    ) -> Arc<Self> {
        Self::build(vault_root, sessions, Some(launcher), projects, bus)
    }

    /// Hands the dispatcher the engine it starts delivery flows on.
    pub fn attach_flows(&self, engine: Arc<FlowEngine>) {
        *lock(&self.flows) = Some(engine);
    }

    fn build(
        vault_root: PathBuf,
        sessions: Arc<SessionManager>,
        launcher: Option<Arc<RunLauncher>>,
        projects: Arc<Projects>,
        bus: Arc<Bus>,
    ) -> Arc<Self> {
        let vault_root = non_empty(&vault_root).map(Path::to_path_buf);
        let initial_state = vault_root.as_deref().map(load_state).unwrap_or_default();
        let written = persisted_form(&initial_state);
        let skill_root = sessions.configured_skill_root();
        Arc::new(Dispatcher {
            vault_root,
            sessions,
            launcher,
            flows: Mutex::new(None),
            projects,
            bus,
            state: Mutex::new(initial_state),
            last_written_state: Mutex::new(written),
            pause_lock: Mutex::new(()),
            skill_root,
            last_sync: Mutex::new(None),
            catalog_cache: Mutex::new(None),
            tick_lock: Mutex::new(()),
            warned_no_vault: AtomicBool::new(false),
            config_error: Mutex::new(None),
            first_tick: AtomicBool::new(true),
            worktree_ops: WorktreeOps::system(),
        })
    }

    /// Spawn the tick timer thread and the bus subscriber thread reacting to session events.
    /// The tick interval is re-read every cycle so a config edit needs no restart.
    pub fn spawn(self: &Arc<Self>, shutdown: Arc<aidp_gateway_base::shutdown::Shutdown>) {
        {
            let me = self.clone();
            let shutdown_tick = shutdown.clone();
            thread::spawn(move || {
                let _loop_guard = aidp_gateway_base::threads::enter_loop(
                    aidp_gateway_base::threads::DISPATCHER_TIMER,
                );
                loop {
                    if shutdown_tick.is_set() {
                        break;
                    }
                    let secs = me.sleep_secs();
                    if !shutdown_tick.sleep(StdDuration::from_secs(secs)) {
                        break;
                    }
                    aidp_gateway_base::threads::guarded(
                        aidp_gateway_base::threads::DISPATCHER_TIMER,
                        || me.tick(TICK_REASON_TIMER),
                    );
                }
            });
        }
        {
            let me = self.clone();
            let shutdown_sweep = shutdown.clone();
            thread::spawn(move || {
                let _loop_guard = aidp_gateway_base::threads::enter_loop(
                    aidp_gateway_base::threads::DISPATCHER_SWEEP,
                );
                loop {
                    aidp_gateway_base::threads::guarded(
                        aidp_gateway_base::threads::DISPATCHER_SWEEP,
                        || me.sweep_worktrees(),
                    );
                    if !shutdown_sweep.sleep(StdDuration::from_secs(SWEEP_INTERVAL_SECS)) {
                        break;
                    }
                }
            });
        }
        {
            let me = self.clone();
            let shutdown_quota = shutdown.clone();
            thread::spawn(move || {
                let _loop_guard = aidp_gateway_base::threads::enter_loop(
                    aidp_gateway_base::threads::DISPATCHER_QUOTA,
                );
                loop {
                    aidp_gateway_base::threads::guarded(
                        aidp_gateway_base::threads::DISPATCHER_QUOTA,
                        || me.feed_subscription_quota(),
                    );
                    if !shutdown_quota.sleep(StdDuration::from_secs(SUBSCRIPTION_QUOTA_SECS)) {
                        break;
                    }
                }
            });
        }
        {
            let me = self.clone();
            let shutdown_bus = shutdown;
            let rx = self.bus.subscribe();
            thread::spawn(move || {
                let _loop_guard = aidp_gateway_base::threads::enter_loop(
                    aidp_gateway_base::threads::DISPATCHER_BUS,
                );
                for ev in rx.iter() {
                    if shutdown_bus.is_set() {
                        break;
                    }
                    aidp_gateway_base::threads::guarded(
                        aidp_gateway_base::threads::DISPATCHER_BUS,
                        || me.on_bus_event(&ev),
                    );
                }
            });
        }
    }

    /// Reads every configured provider quota (cached 60 s) and feeds routing signals and budget state.
    fn feed_subscription_quota(&self) {
        let Some(home) = aidp_util::paths::home_dir() else {
            return;
        };
        let Ok(config) = aidp_agents::ProvidersConfig::load(&home) else {
            return;
        };
        let quotas = crate::provider_quotas::provider_quotas(
            &config,
            self.sessions.known_subscription().as_ref(),
        );
        self.apply_provider_quotas(&config, &quotas, false);
    }

    /// Hands the provider quotas to `SessionManager`, wakes the dispatcher when it waits, and emits
    /// `usage.quotas_updated`. A forced call also refreshes the budget shown, without claiming a ticket.
    pub fn apply_provider_quotas(
        &self,
        config: &aidp_agents::ProvidersConfig,
        quotas: &[aidp_agents::ProviderQuota],
        force_emit: bool,
    ) {
        let changed = self
            .sessions
            .apply_provider_quotas(config, quotas, now_ms());
        let is_waiting = lock(&self.state).mode == Some(DispatcherMode::Waiting);
        if is_waiting {
            self.tick_local(TICK_REASON_QUOTA_UPDATED);
        } else if force_emit {
            self.refresh_budget();
        }
        if force_emit || changed {
            self.bus.emit(
                EVENT_USAGE_QUOTAS_UPDATED,
                report_value(QuotasUpdatedEvent {
                    updated_at: now_iso(),
                    providers: quotas.len(),
                    applied: true,
                }),
            );
        }
    }

    /// Re-evaluates the persisted budget alone. A tick in flight evaluates it itself.
    fn refresh_budget(&self) {
        let Some(_tick_guard) = try_lock(&self.tick_lock) else {
            return;
        };
        let Some(vault) = self.vault_root.as_deref() else {
            return;
        };
        let Ok(store) = TicketStore::open(vault) else {
            return;
        };
        let eval = self.evaluate_idle_budget(&store);
        let mut state = lock(&self.state).clone();
        state.budget = to_budget_state(&eval, &store.config().budget);
        self.write_state(&store, &state);
    }

    /// The budget verdict now, whatever the tickets to launch.
    fn evaluate_idle_budget(&self, store: &TicketStore) -> MultiBudgetEvaluation {
        self.sessions.evaluate_budget(
            &self.sessions.live(),
            &[],
            &self.budget_stats(),
            &store.config().budget,
            now_ms(),
        )
    }

    fn budget_stats(&self) -> budget::BudgetStats {
        self.vault_root
            .as_deref()
            .map(budget::BudgetStats::load)
            .unwrap_or_default()
    }

    /// Seconds the timer thread sleeps: `tick_seconds`, or the time left until `wait_until`, at least 1.
    /// A wait decided at tick N is only re-evaluated once the current sleep elapses.
    fn sleep_secs(&self) -> u64 {
        let base = self.tick_interval_secs();
        let (mode, wait_until) = {
            let s = lock(&self.state);
            (s.mode, s.wait_until.clone())
        };
        if mode != Some(DispatcherMode::Waiting) {
            return base;
        }
        let Some(until_ms) = wait_until.as_deref().and_then(millis_of) else {
            return base;
        };
        let remaining_secs = ((until_ms - now_ms()).max(0) / 1000) as u64;
        base.min(remaining_secs).max(1)
    }

    fn tick_interval_secs(&self) -> u64 {
        let Some(vault) = self.vault_root.as_deref() else {
            return DEFAULT_TICK_SECONDS;
        };
        match TicketStore::open(vault) {
            Ok(store) => u64::from(store.config().dispatcher.tick_seconds.max(1)),
            Err(_) => DEFAULT_TICK_SECONDS,
        }
    }

    /// Rebuild the `TemplateCatalog` at most once per refresh window, else serve the cache.
    /// A template edit takes up to five minutes to show; `aidp ticket plan` always reads fresh.
    fn catalog(&self) -> plan::TemplateCatalog {
        let now = now_ms();
        {
            let cache = lock(&self.catalog_cache);
            if let Some((built_at, cached)) = cache.as_ref() {
                if now - built_at
                    < aidp_core::settings::current()
                        .caches
                        .template_catalog_refresh_ms()
                {
                    return cached.clone();
                }
            }
        }
        let fresh = match &self.skill_root {
            Some(root) => plan::TemplateCatalog::from_skill_root(root),
            None => plan::TemplateCatalog::empty(),
        };
        *lock(&self.catalog_cache) = Some((now, fresh.clone()));
        fresh
    }

    /// The tickets this plan may start, and the keys left out because a flow run still holds them.
    fn plan_candidates(
        &self,
        store: &TicketStore,
        in_progress: Option<Vec<aidp_tickets::model::Ticket>>,
    ) -> (Vec<aidp_tickets::model::Ticket>, Vec<String>) {
        let mut candidates = or_warn(store.list(&ListFilter {
            status: vec![Status::Todo, Status::Queued],
            ..ListFilter::default()
        }));
        // The test lane also takes the issues whose dev flow ended: in progress, phase `to-test`.
        let in_progress = in_progress.unwrap_or_else(|| list_in_progress(store));
        candidates.extend(
            in_progress
                .into_iter()
                .filter(|t| t.autopilot.phase() == model::Phase::ToTest),
        );
        // A ticket still tied to a flow run cannot start: it must not take the slot of the next one.
        let flow_owned: Vec<String> = match lock(&self.flows).clone() {
            Some(engine) => candidates
                .iter()
                .filter(|t| engine.has_active_run(&t.key))
                .map(|t| t.key.clone())
                .collect(),
            None => Vec::new(),
        };
        let flow_owned_keys: HashSet<&str> = flow_owned.iter().map(String::as_str).collect();
        candidates.retain(|t| !flow_owned_keys.contains(t.key.as_str()));
        (candidates, flow_owned)
    }

    /// The worktree holders, the cap warnings of the manual starts and what the lanes already run.
    fn lane_load<'a>(
        &self,
        store: &'a TicketStore,
        candidates: &[aidp_tickets::model::Ticket],
    ) -> (
        HashMap<String, Vec<String>>,
        HashMap<String, String>,
        plan::LaneLoad<'a>,
    ) {
        let bug_keys = if candidates.is_empty() {
            HashSet::new()
        } else {
            or_warn(store.bug_keys())
        };
        let mut holders = if candidates.is_empty() {
            HashMap::new()
        } else {
            self.worktree_holders(store)
        };
        let manual_warnings = exempt_manual_starts(
            candidates,
            &mut holders,
            store.config().dispatcher.max_worktrees_per_project,
            &bug_keys,
        );
        let flows_engine = lock(&self.flows).clone();
        let (dev_flows, bug_flows, test_flows) = flows_engine
            .as_ref()
            .map(|engine| engine.lane_load_with_bugs(&|| or_warn(store.bug_keys())))
            .unwrap_or_default();
        let statuses = or_warn(store.statuses_of(&aidp_tickets::links::blocker_keys(candidates)));
        let lanes = plan::LaneLoad {
            routing: Some(store.routing()),
            dev_flows,
            test_flows,
            bug_flows,
            bug_keys,
            statuses,
        };
        (holders, manual_warnings, lanes)
    }

    /// Build the `DispatchPlan` a real tick would, with running entries and plan-time `updated` snapshots.
    /// Shared by `tick` and `plan_only` so they never disagree about what would run.
    fn build_plan(
        &self,
        store: &TicketStore,
        in_progress: Option<Vec<aidp_tickets::model::Ticket>>,
    ) -> BuiltPlan {
        let running_records = self.sessions.live();

        let native_runs = self.dispatcher_native_runs();
        let running_slots = self.running_slots(&running_records, &native_runs);

        let state_running = self.running_entries_from(&running_records, &native_runs);

        let now = now_ms();

        let (candidates, flow_owned) = self.plan_candidates(store, in_progress);
        let plan_updated_at: HashMap<String, DateTime<Utc>> = candidates
            .iter()
            .map(|t| (t.key.clone(), t.updated))
            .collect();

        let mix: Vec<String> = candidates
            .iter()
            .filter_map(|t| t.template.clone())
            .collect();

        let stats = self.budget_stats();
        let eval = self.sessions.evaluate_budget(
            &running_records,
            &mix,
            &stats,
            &store.config().budget,
            now,
        );
        let verdict = to_plan_verdict(&eval.verdict, eval.custom_why.as_deref());
        let budget_state = to_budget_state(&eval, &store.config().budget);
        let rich_verdict = eval.verdict;

        let catalog = self.catalog();
        let (holders, mut manual_warnings, lanes) = self.lane_load(store, &candidates);
        let mut dispatch_plan = plan::plan(&PlanInputs {
            candidates: &candidates,
            running: &running_slots,
            budget: &verdict,
            templates: &catalog,
            cfg: &store.config().dispatcher,
            worktree_holders: Some(&holders),
            lanes: Some(&lanes),
        });
        dispatch_plan.skipped.extend(
            flow_owned
                .into_iter()
                .map(|key| (key, plan::PlanSkipReason::FlowOwned)),
        );
        for launch in &dispatch_plan.launches {
            if let Some(detail) = &launch.detail {
                manual_warnings
                    .entry(launch.key.clone())
                    .or_insert_with(|| detail.as_str().to_string());
            }
        }

        BuiltPlan {
            dispatch_plan,
            running: state_running,
            updated_at: plan_updated_at,
            rich_verdict,
            budget_state,
            manual_warnings,
        }
    }

    /// Per service, the keys of tickets in progress, in review or blocked that own a live worktree.
    /// Only services with such a ticket are asked, so an idle project costs no git call.
    fn worktree_holders(&self, store: &TicketStore) -> HashMap<String, Vec<String>> {
        let mut candidates_by_service: HashMap<String, Vec<String>> = HashMap::new();
        for ticket in or_warn(store.list(&ListFilter {
            status: vec![Status::InProgress, Status::InReview, Status::Blocked],
            ..ListFilter::default()
        })) {
            candidates_by_service
                .entry(ticket.service)
                .or_default()
                .push(ticket.key);
        }
        let mut holders = HashMap::new();
        for (service, keys) in candidates_by_service {
            let Some(project) = self.projects.get(&service) else {
                continue;
            };
            let live: HashSet<String> = worktrees::list(
                self.worktree_ops.runner.as_ref(),
                Path::new(&project.path),
                store.vault_root(),
            )
            .iter()
            .filter_map(|entry| worktrees::worktree_owner(&entry.path))
            .collect();
            let mut owning: Vec<String> =
                keys.into_iter().filter(|key| live.contains(key)).collect();
            owning.sort();
            holders.insert(service, owning);
        }
        holders
    }

    /// Re-reads the configuration files and logs once whenever their validity changes. A file that
    /// does not parse leaves the dispatcher inert: nothing is claimed, synced or launched.
    pub fn refresh_config_error(&self) -> Option<String> {
        let current = self
            .vault_root
            .as_deref()
            .and_then(aidp_tickets::config::config_error);
        let mut known = lock(&self.config_error);
        if *known != current {
            match &current {
                Some(error) => error!("configuration invalid, the dispatcher is paused: {error}"),
                None => info!("configuration readable again, the dispatcher resumes"),
            }
            known.clone_from(&current);
        }
        current
    }

    /// The reason the configuration files were unusable at the last tick, if they were.
    pub fn config_error(&self) -> Option<String> {
        lock(&self.config_error).clone()
    }

    /// Dry run: builds the same plan a real tick would, launches nothing,
    /// writes nothing.
    pub fn plan_only(&self) -> Value {
        let Some(vault) = self.vault_root.as_deref() else {
            return report_value(UnplannedReport {
                mode: DispatcherMode::NoVault.as_str(),
                launches: Vec::new(),
                skipped: Vec::new(),
            });
        };
        let store = match TicketStore::open(vault) {
            Ok(s) => s,
            Err(e) => {
                return report_value(DispatchErrorReport {
                    error: e.to_string(),
                })
            }
        };
        let built = self.build_plan(&store, None);
        report_value(PlanPreview {
            plan: &built.dispatch_plan,
            mode: store
                .config()
                .dispatcher
                .paused
                .then(|| DispatcherMode::Paused.as_str()),
            budget: &built.budget_state,
        })
    }

    /// One dispatch cycle: never panics, never holds a lock across `start()`, never waits on another tick.
    /// It returns `{"mode": "busy"}` at once when a tick is in flight, and runs the GitHub label write-back and merge probe.
    pub fn tick(&self, reason: &str) -> Value {
        self.tick_inner(reason, TickScope::Housekeeping, None)
    }

    /// Same as [`Dispatcher::tick`] but skips the housekeeping and merge probe for this one call.
    /// For on-demand single-ticket starts, which must not block on network housekeeping.
    pub fn tick_local(&self, reason: &str) -> Value {
        self.tick_inner(reason, TickScope::LaunchOnly, None)
    }

    /// Same as [`Dispatcher::tick_local`], carrying `key` as a force intent for that one ticket.
    /// It is inert outside a budget wait, and a separate method keeps the `tick` signatures unchanged.
    pub fn tick_local_forced(&self, reason: &str, key: &str) -> Value {
        self.tick_inner(reason, TickScope::LaunchOnly, Some(key))
    }

    /// The sweeps and probes of what was already launched. Returns the in-progress list when the
    /// native probe read it and ended no ticket.
    fn follow_started(
        &self,
        store: &TicketStore,
        scope: TickScope,
    ) -> Option<Vec<aidp_tickets::model::Ticket>> {
        if self.first_tick.swap(false, Ordering::SeqCst) {
            self.sweep_orphans(store);
        }

        // A test flow that ended with a failed checkout restore blocks the test lane until redone.
        let flows_engine = lock(&self.flows).clone();
        if let Some(engine) = flows_engine.as_ref() {
            engine.retry_failed_restores();
        }

        if scope == TickScope::LaunchOnly {
            return None;
        }
        let due = match *lock(&self.last_sync) {
            None => true,
            Some(ts) => {
                now_ms() - ts
                    >= aidp_core::settings::current()
                        .caches
                        .merge_probe_interval_ms()
            }
        };
        if due {
            self.probe_reviews(store);
            *lock(&self.last_sync) = Some(now_ms());
        }
        self.probe_native_runs(store)
    }

    fn tick_inner(&self, reason: &str, scope: TickScope, force_key: Option<&str>) -> Value {
        // A forced start is a human's intent that no later tick would replay: it waits its turn.
        let _tick_guard = match try_lock(&self.tick_lock) {
            Some(guard) => guard,
            None if force_key.is_some() => lock(&self.tick_lock),
            None => return busy_report(reason),
        };
        let store = match self.open_for_tick(reason) {
            Ok(store) => store,
            Err(report) => return report,
        };

        let cfg = store.config().dispatcher.clone();

        if let Some(key) = force_key {
            if let Some(report) = self.try_forced(&store, &cfg, reason, key) {
                return report;
            }
        }

        // A budget wait only stops the launches: what already runs is still swept and probed.
        if let Some(report) = self.waiting_noop(&store, reason) {
            self.follow_started(&store, scope);
            return report;
        }

        // Queued launches were already asked for: a pause, which only stops new claims, keeps them.
        self.sessions.drain_queue();

        // A paused dispatcher only stops claiming new tickets (the plan skips them as `paused`):
        // the sweeps, the probes and the lanes of the flows already started go on.
        let shared_in_progress = self.follow_started(&store, scope);

        // The shown mode is `paused` whenever the config pauses, so the wait is read from the
        // budget verdict too.
        let was_waiting = {
            let previous = lock(&self.state);
            previous.mode == Some(DispatcherMode::Waiting)
                || holds_launches(previous.budget.verdict)
        };
        let BuiltPlan {
            dispatch_plan,
            running: mut state_running,
            updated_at: plan_updated_at,
            rich_verdict,
            budget_state,
            manual_warnings,
        } = self.build_plan(&store, shared_in_progress);

        let is_waiting = holds_launches(budget_state.verdict);
        let wait_until = match &rich_verdict {
            budget::Verdict::Wait { until_ms, .. } => iso_of_millis(*until_ms),
            _ => None,
        };

        self.announce_wait_change(
            was_waiting,
            &budget_state,
            &rich_verdict,
            wait_until.as_deref(),
        );

        let mut skipped: Vec<SkippedEntry> = dispatch_plan
            .skipped
            .iter()
            .map(|(key, reason)| SkippedEntry {
                key: key.clone(),
                reason: SkipReasonWire::from(reason).to_string(),
                detail: reason.detail(),
            })
            .collect();

        let launched_sessions =
            self.run_launches(&store, &dispatch_plan, &plan_updated_at, &mut skipped);
        let launched: Vec<String> = launched_sessions
            .iter()
            .map(|session| session.key.clone())
            .collect();
        let launch_warnings =
            self.record_launch_warnings(&mut state_running, &launched_sessions, &manual_warnings);

        let state = DispatcherState {
            mode: Some(if cfg.paused {
                DispatcherMode::Paused
            } else if is_waiting {
                DispatcherMode::Waiting
            } else {
                DispatcherMode::Normal
            }),
            paused: cfg.paused,
            wait_until: if is_waiting { wait_until } else { None },
            last_tick_at: now_iso(),
            last_reason: reason.to_string(),
            slots: SlotsState {
                used: dispatch_plan.slots_used,
                max: dispatch_plan.slots_max,
                test_used: dispatch_plan.test_slots_used,
                test_max: dispatch_plan.test_slots_max,
                bug_used: dispatch_plan.bug_slots_used,
                bug_max: dispatch_plan.bug_slots_max,
            },
            running: state_running,
            last_plan: LastPlan { launched, skipped },
            budget: budget_state,
        };
        self.publish_tick(&store, &state, launch_warnings)
    }

    /// The ticket store of one tick with its settings applied, or the report that ends the tick.
    fn open_for_tick(&self, reason: &str) -> Result<TicketStore, Value> {
        let Some(vault) = self.vault_root.as_deref() else {
            if !self.warned_no_vault.swap(true, Ordering::SeqCst) {
                warn!(
                    "no vault configured (AIDP_VAULT / ~/.aidp/config.json); every tick is a no-op until one is set"
                );
            }
            return Err(idle_report(DispatcherMode::NoVault.as_str(), reason));
        };

        let store = match TicketStore::open(vault) {
            Ok(s) => s,
            Err(e) => {
                error!("cannot open the ticket store at {}: {e}", vault.display());
                return Err(report_value(DispatchErrorReport {
                    error: e.to_string(),
                }));
            }
        };
        aidp_tickets::config::apply_system_settings(vault);

        if let Some(error) = self.refresh_config_error() {
            return Err(invalid_config_report(reason, &error));
        }

        crate::ticket_sync::after_tick(&store);
        Ok(store)
    }

    /// The report of a forced start a wait or a pause lets through, `None` for a normal tick.
    fn try_forced(
        &self,
        store: &TicketStore,
        cfg: &aidp_tickets::config::DispatcherConfig,
        reason: &str,
        key: &str,
    ) -> Option<Value> {
        if let Some(report) = self.try_forced_during_wait(store, reason, key) {
            return Some(report);
        }
        if cfg.paused {
            return self.try_forced_during_pause(store, cfg, reason, key);
        }
        None
    }

    /// Emits `dispatcher.waiting` or `dispatcher.resumed` when the budget wait starts or ends.
    fn announce_wait_change(
        &self,
        was_waiting: bool,
        budget_state: &BudgetState,
        verdict: &budget::Verdict,
        wait_until: Option<&str>,
    ) {
        let is_waiting = holds_launches(budget_state.verdict);
        if is_waiting && !was_waiting {
            let (window, utilization, limit) = match verdict {
                budget::Verdict::Wait {
                    window,
                    utilization,
                    limit,
                    ..
                } => (Some(window.short_key().to_string()), *utilization, *limit),
                _ => (None, budget_state.utilization_5h, budget_state.limit_5h),
            };
            self.bus.emit(
                "dispatcher.waiting",
                report_value(DispatcherWaitingEvent {
                    until: wait_until,
                    window: window.as_deref(),
                    utilization,
                    limit,
                }),
            );
        } else if !is_waiting && was_waiting {
            self.bus.emit(
                "dispatcher.resumed",
                report_value(DispatcherResumedEvent { reason: "budget" }),
            );
        }
    }

    /// Executes every planned launch, adding to `skipped` those that did not start.
    fn run_launches(
        &self,
        store: &TicketStore,
        dispatch_plan: &plan::DispatchPlan,
        plan_updated_at: &HashMap<String, DateTime<Utc>>,
        skipped: &mut Vec<SkippedEntry>,
    ) -> Vec<LaunchedSession> {
        let mut launched = Vec::new();
        for l in &dispatch_plan.launches {
            match self.execute_launch(store, l, plan_updated_at) {
                LaunchAttemptOutcome::Launched(session_id) => launched.push(LaunchedSession {
                    key: l.key.clone(),
                    session_id,
                    service: l.service.clone(),
                }),
                LaunchAttemptOutcome::Skipped { reason, detail } => skipped.push(SkippedEntry {
                    key: l.key.clone(),
                    reason: reason.to_string(),
                    detail,
                }),
            }
        }
        launched
    }

    /// Persists the state of the tick, then emits and returns its report.
    fn publish_tick(
        &self,
        store: &TicketStore,
        state: &DispatcherState,
        warnings: Vec<String>,
    ) -> Value {
        self.write_state(store, state);

        let report = report_value(DispatchReport {
            mode: state
                .paused
                .then(|| DispatcherMode::Paused.as_str().to_string()),
            launched: state.last_plan.launched.clone(),
            skipped: state.last_plan.skipped.clone(),
            slots_used: Some(state.slots.used),
            slots_max: Some(state.slots.max),
            tickets_synced: Some(Value::Null),
            warnings,
            ..DispatchReport::default()
        });
        self.bus.emit(EVENT_DISPATCHER_TICK, report.clone());
        report
    }

    /// Attach each launched manual start's cap warning to its running entry, adding the entry
    /// when the plan-time running list predates the launch. Returns the warnings to report.
    fn record_launch_warnings(
        &self,
        running: &mut Vec<RunningEntry>,
        launched: &[LaunchedSession],
        warnings: &HashMap<String, String>,
    ) -> Vec<String> {
        let mut reported = Vec::new();
        for session in launched {
            let Some(warning) = warnings.get(&session.key) else {
                continue;
            };
            match running.iter_mut().find(|entry| entry.key == session.key) {
                Some(entry) => {
                    if !entry.warnings.contains(warning) {
                        entry.warnings.push(warning.clone());
                    }
                }
                None => running.push(RunningEntry {
                    key: session.key.clone(),
                    session_id: session.session_id.clone(),
                    project: session.service.clone(),
                    started_at: now_iso(),
                    warnings: vec![warning.clone()],
                }),
            }
            reported.push(warning.clone());
        }
        reported
    }

    /// The cap warning of a forced start of `ticket`, `None` when its project is under the cap.
    fn forced_cap_warning(
        &self,
        store: &TicketStore,
        ticket: &aidp_tickets::model::Ticket,
    ) -> Option<String> {
        let holders = self.worktree_holders(store);
        let service_holders = holders.get(&ticket.service).map(Vec::as_slice)?;
        let bug_keys = or_warn(store.bug_keys());
        manual_cap_warning(
            service_holders,
            store.config().dispatcher.max_worktrees_per_project,
            &ticket.key,
            &bug_keys,
        )
    }

    /// Re-read `key`, build its launch and execute it under the `journal_reason` transition.
    /// The warning is the cap warning when the manual start goes over the worktree cap.
    fn run_forced_launch(
        &self,
        store: &TicketStore,
        key: &str,
        journal_reason: &str,
    ) -> ForcedLaunch {
        let ticket = match store.get(key) {
            Ok((ticket, _body, _extra)) => ticket,
            Err(e) => {
                error!("forced start: cannot re-read ticket {key}: {e}");
                return ForcedLaunch::without_session(skipped(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::Vanished,
                ));
            }
        };
        let catalog = self.catalog();
        let built = if ticket.autopilot.phase() == model::Phase::ToTest {
            plan::build_test_launch(&ticket, Some(store.routing()))
        } else {
            plan::build_dispatch_launch(&ticket, &catalog, store.config().dispatcher.launch)
        };
        let launch = match built {
            Ok(launch) => launch,
            Err(skip_reason) => {
                return ForcedLaunch::without_session(LaunchAttemptOutcome::Skipped {
                    reason: (&skip_reason).into(),
                    detail: skip_reason.detail(),
                });
            }
        };
        let warning = self.forced_cap_warning(store, &ticket);
        let plan_updated_at: HashMap<String, DateTime<Utc>> =
            [(ticket.key.clone(), ticket.updated)].into_iter().collect();
        let outcome = self.execute_launch_reason(store, &launch, &plan_updated_at, journal_reason);
        let session = match &outcome {
            LaunchAttemptOutcome::Launched(session_id) => Some(LaunchedSession {
                key: key.to_string(),
                session_id: session_id.clone(),
                service: launch.service,
            }),
            LaunchAttemptOutcome::Skipped { .. } => None,
        };
        ForcedLaunch {
            outcome,
            session,
            warning,
        }
    }

    /// While a budget wait holds and its deadline has not passed, re-check whether any provider
    /// in the routing chain is now positively open (early reset or fallback available); a provider
    /// that reported nothing is not. If still waiting, refresh the persisted budget snapshot and
    /// return a no-op report; `None` lets the caller run a real tick and emit `dispatcher.resumed`.
    fn waiting_noop(&self, store: &TicketStore, reason: &str) -> Option<Value> {
        let prev = lock(&self.state).clone();
        if prev.mode != Some(DispatcherMode::Waiting) {
            return None;
        }
        let until_ms = prev.wait_until.as_deref().and_then(millis_of)?;
        let now = now_ms();
        if now >= until_ms {
            return None;
        }
        let (next_wait_until, next_budget) = if prev.budget.verdict.is_some() {
            let eval = self.evaluate_idle_budget(store);
            let reopened = match eval.verdict {
                budget::Verdict::Allow { max_launches, .. } => max_launches > 0,
                budget::Verdict::Conservative { max_launches, .. } => {
                    max_launches > 0 && eval.snapshot.is_some()
                }
                _ => false,
            };
            if reopened {
                return None;
            }
            let wait_until = match &eval.verdict {
                budget::Verdict::Wait { until_ms, .. } => {
                    iso_of_millis(*until_ms).or(prev.wait_until)
                }
                _ => prev.wait_until,
            };
            (wait_until, to_budget_state(&eval, &store.config().budget))
        } else {
            (prev.wait_until, prev.budget)
        };
        let state = DispatcherState {
            mode: Some(DispatcherMode::Waiting),
            paused: false,
            wait_until: next_wait_until,
            last_tick_at: now_iso(),
            last_reason: reason.to_string(),
            slots: prev.slots.clone(),
            running: prev.running.clone(),
            last_plan: prev.last_plan.clone(),
            budget: next_budget,
        };
        self.write_state(store, &state);
        let report = report_value(DispatchReport {
            mode: Some(DispatcherMode::Waiting.as_str().to_string()),
            slots_used: Some(state.slots.used),
            slots_max: Some(state.slots.max),
            ..DispatchReport::default()
        });
        self.bus.emit(EVENT_DISPATCHER_TICK, report.clone());
        Some(report)
    }

    /// Forced launch of `key` alone during a budget wait, journalled as `forced-over-budget`.
    /// The wait still holds for everyone else; `None` when not waiting so the normal flow runs.
    fn try_forced_during_wait(
        &self,
        store: &TicketStore,
        reason: &str,
        key: &str,
    ) -> Option<Value> {
        let prev = lock(&self.state).clone();
        if prev.mode != Some(DispatcherMode::Waiting) {
            return None;
        }
        let until_ms = prev.wait_until.as_deref().and_then(millis_of)?;
        if now_ms() >= until_ms {
            return None;
        }

        let forced = self.run_forced_launch(store, key, "forced-over-budget");
        let state = DispatcherState {
            mode: Some(DispatcherMode::Waiting),
            paused: false,
            wait_until: prev.wait_until,
            slots: prev.slots,
            budget: prev.budget,
            ..DispatcherState::default()
        };
        Some(self.publish_forced(store, key, reason, forced, state))
    }

    /// Saves `state` completed with what a forced launch of `key` did, and publishes its tick report.
    fn publish_forced(
        &self,
        store: &TicketStore,
        key: &str,
        reason: &str,
        forced: ForcedLaunch,
        mut state: DispatcherState,
    ) -> Value {
        let ForcedLaunch {
            outcome,
            session,
            warning,
        } = forced;
        let (launched, skipped) = match outcome {
            LaunchAttemptOutcome::Launched(_session_id) => (vec![key.to_string()], Vec::new()),
            LaunchAttemptOutcome::Skipped { reason, detail } => (
                Vec::new(),
                vec![SkippedEntry {
                    key: key.to_string(),
                    reason: reason.to_string(),
                    detail,
                }],
            ),
        };

        let mut state_running = self.running_entries();
        let warnings = self.forced_launch_warnings(&mut state_running, session, warning);
        state.last_tick_at = now_iso();
        state.last_reason = reason.to_string();
        state.slots.used = state_running.len();
        state.running = state_running;
        state.last_plan = LastPlan {
            launched: launched.clone(),
            skipped: skipped.clone(),
        };
        self.write_state(store, &state);
        let report = report_value(DispatchReport {
            mode: Some(state.mode.map_or("", DispatcherMode::as_str).to_string()),
            launched,
            skipped,
            slots_used: Some(state.slots.used),
            slots_max: Some(state.slots.max),
            warnings,
            ..DispatchReport::default()
        });
        self.bus.emit(EVENT_DISPATCHER_TICK, report.clone());
        report
    }

    /// Record the cap warning of a forced start that did launch, and return it for the report.
    fn forced_launch_warnings(
        &self,
        running: &mut Vec<RunningEntry>,
        session: Option<LaunchedSession>,
        warning: Option<String>,
    ) -> Vec<String> {
        let (Some(session), Some(warning)) = (session, warning) else {
            return Vec::new();
        };
        let warnings = HashMap::from([(session.key.clone(), warning)]);
        self.record_launch_warnings(running, &[session], &warnings)
    }

    /// Forced launch of `key` alone during a config pause, journalled as `forced-over-pause`.
    /// It still enforces the slot ceiling and leaves the per-project rule to `start()`.
    fn try_forced_during_pause(
        &self,
        store: &TicketStore,
        cfg: &aidp_tickets::config::DispatcherConfig,
        reason: &str,
        key: &str,
    ) -> Option<Value> {
        let running = self.running_slots(&self.sessions.live(), &self.dispatcher_native_runs());
        let flows_engine = lock(&self.flows).clone();
        let (dev_flows, bug_flows, _) = flows_engine
            .as_ref()
            .map(|engine| engine.lane_load_with_bugs(&|| or_warn(store.bug_keys())))
            .unwrap_or_default();
        let lanes = plan::LaneLoad {
            dev_flows,
            bug_flows,
            bug_keys: or_warn(store.bug_keys()),
            ..plan::LaneLoad::default()
        };
        let (dev_used, bug_used) = plan::lane_usage(&running, &lanes);
        let slots_max = cfg.slots as usize;
        let lane_full = if lanes.bug_keys.contains(key) {
            bug_used >= cfg.bug_slots as usize
        } else {
            dev_used >= slots_max
        };

        let forced = if lane_full {
            ForcedLaunch::without_session(skipped(
                aidp_tickets::models::enums::launch_failure::LaunchFailure::NoSlot,
            ))
        } else {
            self.run_forced_launch(store, key, FORCED_OVER_PAUSE_REASON)
        };
        let state = DispatcherState {
            mode: Some(DispatcherMode::Paused),
            paused: true,
            wait_until: None,
            slots: SlotsState {
                max: slots_max,
                test_max: cfg.test_slots as usize,
                bug_max: cfg.bug_slots as usize,
                ..SlotsState::default()
            },
            budget: lock(&self.state).budget.clone(),
            ..DispatcherState::default()
        };
        Some(self.publish_forced(store, key, reason, forced, state))
    }

    /// The live native runs the dispatcher started. Their sessions carry the `run` origin, so
    /// the run itself is what holds the slot.
    fn dispatcher_native_runs(&self) -> Vec<NativeRunView> {
        let Some(launcher) = &self.launcher else {
            return Vec::new();
        };
        launcher
            .native()
            .list()
            .into_iter()
            .filter(|view| is_live_native(view.status))
            .filter(|view| {
                let origin = view.request.origin.as_ref();
                origin.and_then(dispatcher_ticket_key).is_some()
            })
            .collect()
    }

    /// What occupies projects and slots: the live sessions and the dispatcher's native runs.
    fn running_slots(
        &self,
        records: &[aidp_gateway_base::models::session_record::SessionRecord],
        native_runs: &[NativeRunView],
    ) -> Vec<plan::RunningSlot> {
        let slot = |project: &str, origin: &Origin, started_at: &str, cwd: &str| {
            let known = self.projects.get(project);
            plan::RunningSlot {
                project: known
                    .as_ref()
                    .map_or_else(|| project.to_string(), |p| p.name.clone()),
                origin_kind: origin.kind.clone(),
                ticket_key: dispatcher_ticket_key(origin).map(str::to_string),
                started_at_ms: millis_of(started_at).unwrap_or(0),
                // Unknown project: keep the old behaviour (the session occupies it).
                main_checkout: known
                    .as_ref()
                    .is_none_or(|p| plan::is_main_checkout(cwd, &p.path)),
                // Without a `test_checkout` the test lane works in the main checkout.
                test_checkout: in_test_checkout(known.as_ref(), cwd),
            }
        };
        let sessions = records
            .iter()
            .map(|rec| slot(&rec.project_name, &rec.origin, &rec.started_at, &rec.cwd));
        let runs = native_runs.iter().filter_map(|view| {
            Some(slot(
                &view.request.project_id,
                view.request.origin.as_ref()?,
                &view.started_at,
                &view.workspace.to_string_lossy(),
            ))
        });
        sessions.chain(runs).collect()
    }

    /// The dispatcher-owned `RunningEntry` rows for `dispatcher.json`, read fresh from what runs.
    /// Shared so the forced paths need not rebuild the whole plan.
    fn running_entries(&self) -> Vec<RunningEntry> {
        self.running_entries_from(&self.sessions.live(), &self.dispatcher_native_runs())
    }

    fn running_entries_from(
        &self,
        running_records: &[aidp_gateway_base::models::session_record::SessionRecord],
        native_runs: &[NativeRunView],
    ) -> Vec<RunningEntry> {
        // A launch warning stays on its entry for as long as the launch runs.
        let warnings: HashMap<String, Vec<String>> = lock(&self.state)
            .running
            .iter()
            .map(|entry| (entry.session_id.clone(), entry.warnings.clone()))
            .collect();
        let warnings_of = |id: &str| warnings.get(id).cloned().unwrap_or_default();
        let sessions = running_records.iter().filter_map(|rec| {
            let key = dispatcher_ticket_key(&rec.origin)?.to_string();
            Some(RunningEntry {
                key,
                session_id: rec.id.clone(),
                project: rec.project_name.clone(),
                started_at: rec.started_at.clone(),
                warnings: warnings_of(&rec.id),
            })
        });
        let runs = native_runs.iter().filter_map(|view| {
            let key = dispatcher_ticket_key(view.request.origin.as_ref()?)?.to_string();
            Some(RunningEntry {
                key,
                session_id: view.run_id.clone(),
                project: self
                    .projects
                    .get(&view.request.project_id)
                    .map_or_else(|| view.request.project_id.clone(), |p| p.name),
                started_at: view.started_at.clone(),
                warnings: warnings_of(&view.run_id),
            })
        });
        sessions.chain(runs).collect()
    }

    fn write_state(&self, store: &TicketStore, state: &DispatcherState) {
        // A pause written after this tick read the config wins: re-read it under `pause_lock`.
        let _pause_guard = lock(&self.pause_lock);
        let mut state = state.clone();
        if let Some(vault) = self.vault_root.as_deref() {
            let paused = aidp_tickets::config::load(vault).dispatcher.paused;
            if state.paused != paused {
                apply_pause(&mut state, paused);
            }
        }
        let state = &state;
        *lock(&self.state) = state.clone();
        let form = persisted_form(state);
        let mut last = lock(&self.last_written_state);
        if *last == form {
            return;
        }
        match aidp_tickets::state_access::save_document(
            store.vault_root(),
            META_DISPATCHER_STATE,
            state,
        ) {
            Ok(()) => *last = form,
            Err(e) => error!("cannot persist the dispatcher state: {e:#}"),
        }
    }

    pub fn state_json(&self) -> Value {
        let mut state = lock(&self.state).clone();
        let config_error = self.config_error();
        if config_error.is_some() {
            state.mode = Some(DispatcherMode::Paused);
            state.paused = true;
        }
        report_value(DispatcherStateReport {
            state,
            config_error,
        })
    }

    /// Budget explainer for `GET /api/dispatcher/budget`: persisted verdict, live windows, reserves, stats.
    /// The verdict is never recomputed here, so it cannot drift from the tick's decision.
    pub fn budget_json(&self) -> Value {
        let persisted = lock(&self.state).budget.clone();

        let info = self.sessions.rate_limit();
        let live = info.as_ref().map(|info| {
            let window = |w: &aidp_agents::models::rate_limit_window::RateLimitWindow| LiveWindow {
                utilization: w.utilization,
                resets_at: iso_of_millis(w.resets_at * 1000),
                level: aidp_api_types::UsageLevel::of_used(w.utilization),
            };
            LiveRateLimit {
                status: &info.status,
                is_using_overage: info.is_using_overage,
                five_hour: info.five_hour.as_ref().map(window),
                seven_day: info.seven_day.as_ref().map(window),
                observed_at: iso_of_millis(info.observed_at),
            }
        });

        let budget_cfg = self
            .vault_root
            .as_deref()
            .map(|vault| aidp_tickets::config::load(vault).budget)
            .unwrap_or_default();
        let stats = self.budget_stats();

        report_value(BudgetExplainer {
            verdict: &persisted,
            live,
            reserves: BudgetReserves {
                five_hour: persisted.reserve_5h,
                seven_day: persisted.reserve_7d,
                learned: budget_cfg.learn,
            },
            unreflected: persisted.unreflected,
            stats: &stats,
        })
    }

    /// Set `dispatcher.paused` in `config.yaml`, then refresh the cache and emit.
    /// The leaf is patched in place so comments, blank lines and key order survive; the whole `Config`
    /// is re-serialized only when the file is missing or its shape is out of reach of the patch.
    pub fn set_paused(&self, paused: bool, actor: &str) -> anyhow::Result<bool> {
        let Some(vault) = self.vault_root.as_deref() else {
            anyhow::bail!("cannot change the pause state: no vault configured");
        };
        if let Some(error) = aidp_tickets::config::config_error(vault) {
            return Err(aidp_gateway_base::models::api_refusal::ApiRefusal {
                status: aidp_gateway_base::models::enums::api_status::ApiStatus::Conflict,
                message: format!(
                    "cannot change the pause state, the file is left untouched: {error}"
                ),
            }
            .into());
        }
        let _config_guard = aidp_tickets::config::lock_updates();
        let _pause_guard = lock(&self.pause_lock);
        let mut cfg = aidp_tickets::config::load(vault);
        if cfg.dispatcher.paused == paused {
            return Ok(paused);
        }
        cfg.dispatcher.paused = paused;
        let path = aidp_tickets::state_access::config_file(vault)?;
        let text = match patched_paused_text(&path, paused) {
            Some(text) => text,
            None => serde_yaml::to_string(&cfg)?,
        };
        aidp_gateway_base::store::write_text(&path, &text)?;
        apply_pause(&mut lock(&self.state), paused);
        let event = DispatcherPausedChangedEvent {
            paused,
            actor: actor.to_string(),
            at: now_iso(),
        };
        self.bus.emit(
            EVENT_DISPATCHER_PAUSED_CHANGED,
            serde_json::to_value(event)?,
        );
        Ok(paused)
    }

    /// PR search order: `pr/pr.json`, then `outputs.pr_url` in the stored run state, then `changes::pr_for_branch`.
    /// Only the last shells out to `gh`, so never call it on a per-tick path.
    fn find_pr(
        &self,
        cwd: &str,
        workflow_run_id: Option<&str>,
        key: &str,
    ) -> Option<lifecycle::PrInfo> {
        let run_dir = workflow_run_id.and_then(|run_id| self.run_dir_of(cwd, run_id));
        if let Some(dir) = &run_dir {
            if let Some(pr) = read_pr_json(&dir.join(PR_DIR).join(PR_FILE)) {
                return Some(pr);
            }
            if let Some(pr) = read_pr_url_from_run_state(dir) {
                return Some(pr);
            }
        }
        TICKET_BRANCH_PREFIXES
            .iter()
            .find_map(|prefix| {
                aidp_gateway_sessions::changes::pr_for_branch(
                    Path::new(cwd),
                    &format!("{prefix}{key}"),
                )
                .ok()
                .flatten()
            })
            .map(|v| json_value_to_pr_info(&v))
    }

    /// One `Launch` from the plan: re-read, project resolution, queued transition, inputs file, `start()`.
    /// The outcome is then reconciled.
    fn execute_launch(
        &self,
        store: &TicketStore,
        l: &plan::Launch,
        plan_updated_at: &HashMap<String, DateTime<Utc>>,
    ) -> LaunchAttemptOutcome {
        self.execute_launch_reason(store, l, plan_updated_at, DISPATCH_REASON)
    }

    /// Same as [`Dispatcher::execute_launch`] but journals `reason` on the queued transition.
    /// Forced launches pass `forced-over-budget` or `forced-over-pause` to stay distinguishable.
    #[tracing::instrument(
        skip_all,
        fields(run_id = tracing::field::Empty, ticket_key = %l.key, session_id = tracing::field::Empty)
    )]
    fn execute_launch_reason(
        &self,
        store: &TicketStore,
        l: &plan::Launch,
        plan_updated_at: &HashMap<String, DateTime<Utc>>,
        reason: &str,
    ) -> LaunchAttemptOutcome {
        let (body, project) = match self.launchable(store, l, plan_updated_at) {
            Ok(launchable) => launchable,
            Err(outcome) => return outcome,
        };

        // A flow owns its PR, and a manual or forced start means "run it": neither is
        // short-circuited by an open PR (the issue stays in its lane until `to-test`).
        let adoptable = l.flow.is_none()
            && !l.manual
            && reason == DISPATCH_REASON
            && store.config().dispatcher.launch != DispatcherLaunch::Flow;
        if adoptable {
            if let Some(outcome) = self.adopt_existing_pr(store, &l.key, &project.path) {
                return outcome;
            }
        }

        if l.flow.is_some() || store.config().dispatcher.launch == DispatcherLaunch::Flow {
            return self.start_delivery_flow(store, l);
        }

        if self.native_workspace_busy(&project.path, &l.key) {
            return skipped(
                aidp_tickets::models::enums::launch_failure::LaunchFailure::WorkspaceBusy,
            );
        }

        let ticket = match self.queue_ticket(store, l, reason) {
            Ok(ticket) => ticket,
            Err(outcome) => return outcome,
        };
        let inputs_path = match write_launch_inputs(store, l, &body) {
            Ok(path) => path,
            Err(outcome) => return outcome,
        };

        let req = dispatcher_start_request(
            &project.id,
            l,
            &ticket.summary,
            &inputs_path,
            &store.config().dispatcher,
        );

        let started = match self.launch_run(req) {
            Ok(launch) => launch,
            Err(e) => {
                error!("start() failed for {}: {e}", l.key);
                return start_failure_outcome(&e);
            }
        };

        let launch = match started {
            LaunchedRun::Native { run_id } => {
                return self.record_started(store, l, &run_id, Some(run_id.clone()));
            }
            LaunchedRun::Session(launch) => launch,
        };

        match reconcile_launch(&launch, |id| {
            self.sessions.withdraw_queued(id).unwrap_or_else(|error| {
                tracing::warn!(%error, "queued launch not withdrawn");
                false
            })
        }) {
            LaunchOutcome::Started(session_id) => self.record_started(store, l, &session_id, None),
            LaunchOutcome::Requeued(queue_id) => self.requeue_after_race(store, &l.key, &queue_id),
        }
    }

    /// Re-reads a planned ticket: its body and project, unless it changed or names no project.
    fn launchable(
        &self,
        store: &TicketStore,
        l: &plan::Launch,
        plan_updated_at: &HashMap<String, DateTime<Utc>>,
    ) -> Result<(String, aidp_gateway_sessions::projects::Project), LaunchAttemptOutcome> {
        let (ticket, body, _extra) = match store.get(&l.key) {
            Ok(v) => v,
            Err(e) => {
                error!("cannot re-read ticket {}: {e}", l.key);
                return Err(skipped(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::Vanished,
                ));
            }
        };
        if plan_updated_at.get(&l.key) != Some(&ticket.updated) {
            return Err(skipped(
                aidp_tickets::models::enums::launch_failure::LaunchFailure::ChangedSincePlan,
            ));
        }

        let Some(project) = self.projects.get(&l.service) else {
            return Err(skipped_with_detail(
                aidp_tickets::models::enums::launch_failure::LaunchFailure::NeedsRouting,
                format!(
                    "no project named `{}` — run `aidp ticket route {} <service>`",
                    l.service, l.key
                ),
            ));
        };
        Ok((body, project))
    }

    /// Moves the ticket to `queued`, journals `reason` and announces it.
    fn queue_ticket(
        &self,
        store: &TicketStore,
        l: &plan::Launch,
        reason: &str,
    ) -> Result<aidp_tickets::model::Ticket, LaunchAttemptOutcome> {
        let (ticket, queued_from) = match store.update_with(&l.key, |fresh, _, _| {
            let from = fresh.status;
            if from == Status::Queued {
                return Ok(Ok(from));
            }
            Ok(
                model::guard(from, Status::Queued, Actor::Dispatcher, false).map(|()| {
                    fresh.status = Status::Queued;
                    from
                }),
            )
        }) {
            Ok((updated, Ok(from))) => (updated, from),
            Ok((_, Err(e))) => {
                error!("cannot queue {}: {e}", l.key);
                return Err(skipped(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::IllegalTransition,
                ));
            }
            Err(e) => {
                error!("cannot save {} as queued: {e}", l.key);
                return Err(skipped(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::SaveFailed,
                ));
            }
        };
        let queued_event = Event::new(
            ticket.key.clone(),
            Some(queued_from),
            Status::Queued,
            Actor::Dispatcher,
        )
        .with_reason(reason.to_string());
        ledger::append(store.vault_root(), &queued_event);
        emit_ticket_status(&self.bus, &ticket.key, Status::Queued.as_str());
        Ok(ticket)
    }

    /// Puts a ticket whose queued launch was withdrawn back to `todo`.
    fn requeue_after_race(
        &self,
        store: &TicketStore,
        key: &str,
        queue_id: &str,
    ) -> LaunchAttemptOutcome {
        let requeued = store.update(key, |fresh, _, _| {
            let from = fresh.status;
            let event = guard_and_build_event(
                "cannot requeue after queue-race",
                &fresh.key,
                from,
                Status::Todo,
                format!("queue-race:{queue_id}"),
                None,
            );
            if event.is_some() {
                fresh.status = Status::Todo;
            }
            Ok(event)
        });
        match requeued {
            Ok(Some(event)) => {
                ledger::append(store.vault_root(), &event);
                emit_ticket_status(&self.bus, key, Status::Todo.as_str());
            }
            Ok(None) => {}
            Err(e) => error!("cannot save {key} after queue-race: {e}"),
        }
        skipped(aidp_tickets::models::enums::launch_failure::LaunchFailure::QueueRace)
    }

    /// Starts the routed flow of the ticket instead of a session, then moves it to `in-progress`.
    /// A ticket with an active flow run is skipped, never started twice.
    fn start_delivery_flow(&self, store: &TicketStore, l: &plan::Launch) -> LaunchAttemptOutcome {
        let Some(engine) = lock(&self.flows).clone() else {
            return skipped(
                aidp_tickets::models::enums::launch_failure::LaunchFailure::FlowUnavailable,
            );
        };
        let Some(flow) = l.flow.as_deref() else {
            let reason = plan::PlanSkipReason::NoFlow;
            return LaunchAttemptOutcome::Skipped {
                reason: (&reason).into(),
                detail: reason.detail(),
            };
        };
        let Ok((ticket, _, _)) = store.get(&l.key) else {
            return skipped(aidp_tickets::models::enums::launch_failure::LaunchFailure::Vanished);
        };
        let ticket_value = match serde_json::to_value(&ticket) {
            Ok(value) => value,
            Err(e) => return start_failure_outcome(&e.into()),
        };
        match engine.start(ticket_value, Some(flow), None) {
            Ok(state) => self.record_flow_started(store, l, &state.def.id),
            Err(e) => match FlowEngineError::of(&e) {
                Some(FlowEngineError::Conflict { .. }) => {
                    skipped(aidp_tickets::models::enums::launch_failure::LaunchFailure::FlowActive)
                }
                _ => {
                    error!("flow start failed for {}: {e}", l.key);
                    start_failure_outcome(&e)
                }
            },
        }
    }

    /// Re-reads the ticket the flow may already have touched, then marks it driven by `flow_id`.
    fn record_flow_started(
        &self,
        store: &TicketStore,
        l: &plan::Launch,
        flow_id: &str,
    ) -> LaunchAttemptOutcome {
        let flow_ref = format!("{FLOW_SESSION_PREFIX}{}", l.key);
        let started = store.update_with(&l.key, |ticket, _, _| {
            let from = ticket.status;
            let moves = from != Status::InProgress;
            if moves {
                if let Err(e) = model::guard(from, Status::InProgress, Actor::Flow, false) {
                    return Ok(Err(e));
                }
            }
            ticket.status = Status::InProgress;
            ticket.autopilot.flow = Some(flow_id.to_string());
            ticket.autopilot.set_phase(
                if l.test {
                    model::Phase::Testing
                } else {
                    model::Phase::Dev
                },
                SystemClock.now_utc(),
            );
            ticket.autopilot.branch = Some(branch_for_ticket(ticket.r#type, &l.key));
            ticket.autopilot.started_at = Some(SystemClock.now_utc());
            ticket.autopilot.blocked_reason = None;
            Ok(Ok((from, moves)))
        });
        let (ticket, (from, moves)) = match started {
            Ok((ticket, Ok(moved))) => (ticket, moved),
            Ok((_, Err(e))) => {
                warn!("cannot start {} under a flow: {e}", l.key);
                return LaunchAttemptOutcome::Launched(flow_ref);
            }
            Err(e)
                if e.downcast_ref::<aidp_core::domain_error::DomainError>()
                    .is_some() =>
            {
                return skipped(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::Vanished,
                );
            }
            Err(e) => {
                error!("cannot save {} as flow-started: {e}", l.key);
                return LaunchAttemptOutcome::Launched(flow_ref);
            }
        };
        if moves {
            ledger::append(
                store.vault_root(),
                &Event::new(
                    ticket.key.clone(),
                    Some(from),
                    Status::InProgress,
                    Actor::Flow,
                )
                .with_reason(FlowTicketReason::Started.as_str().to_string()),
            );
        }
        emit_ticket_status(&self.bus, &ticket.key, ticket.status.as_str());
        LaunchAttemptOutcome::Launched(flow_ref)
    }

    /// Starts `req` through the launcher when there is one, else as a legacy session.
    fn launch_run(&self, req: StartRequest) -> anyhow::Result<LaunchedRun> {
        match &self.launcher {
            Some(launcher) => launcher.launch(req, true),
            None => Ok(LaunchedRun::Session(self.sessions.start(req)?)),
        }
    }

    /// True when a session or a live native run already holds the ticket's workspace.
    fn native_workspace_busy(&self, project_path: &str, key: &str) -> bool {
        let (Some(launcher), Some(vault)) = (&self.launcher, self.vault_root.as_deref()) else {
            return false;
        };
        let repo = aidp_core::vault::repo_segment(Path::new(project_path));
        let workspace = aidp_gateway_flows::flows::lock::workspace_key(vault, &repo, key);
        self.sessions.is_workspace_busy(&workspace)
            || launcher.native().list().iter().any(|view| {
                is_live_native(view.status) && view.request.ticket.as_deref() == Some(key)
            })
    }

    /// Moves the ticket to `in-progress` for the launched `session_id`, with `run_id` set for a native run.
    fn record_started(
        &self,
        store: &TicketStore,
        l: &plan::Launch,
        session_id: &str,
        run_id: Option<String>,
    ) -> LaunchAttemptOutcome {
        tracing::Span::current().record(
            aidp_gateway_base::observability::FIELD_SESSION_ID,
            session_id,
        );
        info!(ticket_key = %l.key, session_id = %session_id, "session launched");
        match store.update(&l.key, |ticket, _, _| {
            Ok(lifecycle::on_started(
                ticket,
                session_id,
                run_id,
                &feature_branch(&l.key),
            ))
        }) {
            Ok(Some(event)) => ledger::append(store.vault_root(), &event),
            Ok(None) => warn!("{} not moved to in-progress: move refused", l.key),
            Err(e) => error!("cannot save {} as started: {e}", l.key),
        }
        let started = TicketStartedEvent {
            key: &l.key,
            session_id,
            project: &l.service,
        };
        match serde_json::to_value(&started) {
            Ok(payload) => {
                self.bus.emit("ticket.started", payload);
            }
            Err(e) => error!("cannot serialize ticket.started for {}: {e}", l.key),
        }
        LaunchAttemptOutcome::Launched(session_id.to_string())
    }

    /// The vault run directory of `run_id`: the native manager's, else found from `cwd`.
    fn run_dir_of(&self, cwd: &str, run_id: &str) -> Option<PathBuf> {
        self.launcher
            .as_ref()
            .and_then(|launcher| launcher.native().get(run_id))
            .map(|view| view.run_dir)
            .or_else(|| {
                aidp_gateway_sessions::runs::resolve_run(cwd, Some(run_id)).map(|run| run.run_dir)
            })
    }

    /// Ends the `in-progress` tickets whose native run stopped, with the PR the run opened.
    /// Returns the in-progress list it read when it ended no ticket, so the plan reuses it.
    fn probe_native_runs(&self, store: &TicketStore) -> Option<Vec<aidp_tickets::model::Ticket>> {
        let launcher = self.launcher.as_ref()?;
        let in_progress = list_in_progress(store);
        let mut ended_any = false;
        for candidate in &in_progress {
            let Some(run_id) = candidate.autopilot.run_id.clone() else {
                continue;
            };
            let Some(outcome) = launcher
                .native()
                .get(&run_id)
                .and_then(|view| native_outcome(view.status))
            else {
                continue;
            };
            let Some(project) = self.projects.get(&candidate.service) else {
                continue;
            };
            let Ok((ticket, _, _)) = store.get(&candidate.key) else {
                continue;
            };
            ended_any = true;
            let pr = self.find_pr(&project.path, Some(&run_id), &ticket.key);
            if let Err(e) = self.end_ticket(store, &candidate.key, outcome, pr, false) {
                error!("cannot save {} after native run end: {e}", ticket.key);
            }
        }
        (!ended_any).then_some(in_progress)
    }

    /// Moves the ticket of an ended session or run on, journals it and announces its status;
    /// `None` when the move is refused. `announce_review` also publishes a PR now in review.
    fn end_ticket(
        &self,
        store: &TicketStore,
        key: &str,
        outcome: lifecycle::SessionOutcome,
        pr: Option<lifecycle::PrInfo>,
        announce_review: bool,
    ) -> anyhow::Result<Option<aidp_tickets::model::Ticket>> {
        let cfg = store.config().dispatcher.clone();
        let (ticket, event) = store.update_with(key, |fresh, _, _| {
            Ok(lifecycle::on_ended(fresh, outcome, pr.clone(), &cfg))
        })?;
        let Some(event) = event else {
            return Ok(None);
        };
        ledger::append(store.vault_root(), &event);
        if announce_review && ticket.status == Status::InReview {
            if let Some(p) = &pr {
                self.bus.emit(
                    "ticket.reviewed",
                    report_value(TicketReviewedEvent { key, pr: &p.url }),
                );
            }
        }
        emit_ticket_status(&self.bus, key, ticket.status.as_str());
        Ok(Some(ticket))
    }

    /// Adopts the pull request `ticket` already has instead of launching a session.
    /// An open one moves it to `in-review`, a merged one to `done`; closed unmerged is ignored.
    fn adopt_existing_pr(
        &self,
        store: &TicketStore,
        key: &str,
        cwd: &str,
    ) -> Option<LaunchAttemptOutcome> {
        let candidate = match crate::pr_adoption::find_for_ticket(Path::new(cwd), key) {
            Ok(found) => found?,
            Err(e) => {
                if !self.has_github_origin(Path::new(cwd)) {
                    return None;
                }
                warn!("cannot check the pull requests of {key}: {}", e.detail());
                return Some(skipped_with_detail(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::PrCheckFailed,
                    e.detail(),
                ));
            }
        };
        let adopted = store.update_with(key, |ticket, _, _| {
            Ok(lifecycle::adopt(
                ticket,
                candidate.adopted.clone(),
                Actor::Dispatcher,
                SystemClock.now_utc(),
            ))
        });
        let (ticket, event) = match adopted {
            Ok((ticket, Ok(event))) => (ticket, event),
            Ok((_, Err(e))) => {
                error!("cannot adopt PR for {key}: {e}");
                return None;
            }
            Err(e) => {
                error!("cannot save {key} after adoption: {e}");
                return Some(skipped(
                    aidp_tickets::models::enums::launch_failure::LaunchFailure::SaveFailed,
                ));
            }
        };
        self.announce_adoption(&ticket, &event);
        let reason = event.reason.unwrap_or_default();
        Some(skipped_with_detail(reason, candidate.adopted.pr.url))
    }

    /// Whether `origin` of the clone at `cwd` is on github.com, as git reads it.
    fn has_github_origin(&self, cwd: &Path) -> bool {
        ToolClient::git(self.worktree_ops.runner.as_ref(), cwd)
            .text(&["remote", "get-url", ORIGIN_REMOTE])
            .is_ok_and(|url| crate::doctor::harness_repos::remote_repo(&url).is_some())
    }

    /// Journals the adoption transition (already saved) and announces it.
    fn announce_adoption(&self, ticket: &aidp_tickets::model::Ticket, event: &Event) {
        if let Some(vault) = self.vault_root.as_deref() {
            ledger::append(vault, event);
        }
        emit_ticket_status(&self.bus, &ticket.key, ticket.status.as_str());
    }

    /// Adopts the pull request `reference` (url or number) for `key` as a human.
    /// An unknown ticket, project or pull request is `NotFound`; a closed or illegal one is `Conflict`.
    pub fn adopt_ticket(
        &self,
        store: &TicketStore,
        key: &str,
        reference: &str,
    ) -> anyhow::Result<AdoptResponse> {
        let (ticket, _, _) = store
            .get(key)
            .map_err(|e| anyhow::Error::new(DomainError::NotFound(e.to_string())))?;
        let project = self.projects.get(&ticket.service).ok_or_else(|| {
            DomainError::NotFound(format!("no project named `{}`", ticket.service))
        })?;
        let view =
            crate::pr_adoption::view_pr(Path::new(&project.path), reference).ok_or_else(|| {
                DomainError::NotFound(format!("pull request `{reference}` not found"))
            })?;
        let candidate = match crate::pr_adoption::classify_view(&view, &feature_branch(key)) {
            PrClassification::Adoptable(candidate) => candidate,
            PrClassification::ClosedUnmerged => {
                return Err(DomainError::Conflict(format!(
                    "pull request `{reference}` is closed without being merged"
                ))
                .into())
            }
        };
        let (ticket, adopted) = store.update_with(key, |fresh, _, _| {
            Ok(lifecycle::adopt(
                fresh,
                candidate.adopted.clone(),
                Actor::Human,
                SystemClock.now_utc(),
            ))
        })?;
        let event = adopted.map_err(|e| DomainError::Conflict(e.to_string()))?;
        self.announce_adoption(&ticket, &event);
        let (_, body, _) = store.get(key)?;
        Ok(AdoptResponse { ticket, body })
    }

    /// On the first non-paused tick: orphan every `in-progress` ticket whose session is not running.
    /// Such tickets were put in progress by this dispatcher alone, so no origin check is needed.
    fn sweep_orphans(&self, store: &TicketStore) {
        let running_ids: HashSet<String> = self
            .sessions
            .live()
            .into_iter()
            .map(|r| r.id)
            .chain(self.live_native_run_ids())
            .collect();

        let in_progress = or_warn(store.list(&ListFilter {
            status: vec![Status::InProgress],
            ..ListFilter::default()
        }));

        for candidate in in_progress {
            let Some(session_id) = candidate.autopilot.session_id.clone() else {
                continue;
            };
            if running_ids.contains(&session_id) {
                continue;
            }
            // A native run that ended while the daemon was down has its own outcome: the probe
            // applies it.
            let native = self
                .launcher
                .as_ref()
                .zip(candidate.autopilot.run_id.as_deref());
            if native.is_some_and(|(launcher, run)| launcher.native().get(run).is_some()) {
                continue;
            }
            let Ok((ticket, _, _)) = store.get(&candidate.key) else {
                continue;
            };
            let cwd = self.projects.get(&ticket.service).map(|p| p.path);
            let workflow_run_id = self
                .sessions
                .get(&session_id)
                .and_then(|record| record.workflow_run_id)
                .or_else(|| ticket.autopilot.run_id.clone());
            let pr = cwd
                .as_ref()
                .and_then(|cwd| self.find_pr(cwd, workflow_run_id.as_deref(), &ticket.key));
            let orphaned = lifecycle::SessionOutcome::Orphaned;
            if let Err(e) = self.end_ticket(store, &candidate.key, orphaned, pr, false) {
                error!("cannot save {} during orphan sweep: {e}", ticket.key);
            }
        }
    }

    /// The ids of the native runs that are still executing or waiting on a human.
    fn live_native_run_ids(&self) -> Vec<String> {
        self.launcher
            .as_ref()
            .map(|launcher| {
                launcher
                    .native()
                    .list()
                    .into_iter()
                    .filter(|view| is_live_native(view.status))
                    .map(|view| view.run_id)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Move `in-review` tickets with a PR number to merged or closed as `gh pr view` reports.
    /// It shells out to `gh` once per ticket, so it only runs on the housekeeping tick.
    fn probe_reviews(&self, store: &TicketStore) {
        let in_review = or_warn(store.list(&ListFilter {
            status: vec![Status::InReview],
            ..ListFilter::default()
        }));

        for candidate in in_review {
            let recorded_number = candidate.autopilot.pr.as_ref().and_then(|pr| pr.number);
            let flow_owned = candidate.autopilot.flow.is_some();
            if recorded_number.is_none() && !flow_owned {
                continue;
            }
            let Some(project) = self.projects.get(&candidate.service) else {
                continue;
            };
            let references = merge_probe_references(&candidate.key, recorded_number, flow_owned);
            let Some(view) = first_pr_view(&references, |reference| {
                aidp_gateway_sessions::changes::pr_for_branch(Path::new(&project.path), reference)
                    .ok()
                    .flatten()
            }) else {
                continue;
            };
            let Some(pr_state) = final_pr_state(&view) else {
                continue;
            };
            if flow_owned {
                if matches!(
                    pr_state,
                    aidp_tickets::models::enums::pr_state::PrState::Merged
                ) {
                    self.feed_flow_merge(&candidate, &view);
                }
                continue;
            }

            let changed = store.update_with(&candidate.key, |ticket, _, _| {
                if ticket.status == Status::Done {
                    return Ok(None);
                }
                Ok(lifecycle::on_pr_state(ticket, pr_state))
            });
            let (ticket, event) = match changed {
                Ok((ticket, Some(event))) => (ticket, event),
                Ok((_, None)) => continue,
                Err(e) => {
                    error!("cannot save {} after pr state change: {e}", candidate.key);
                    continue;
                }
            };
            ledger::append(store.vault_root(), &event);
            emit_ticket_status(&self.bus, &ticket.key, ticket.status.as_str());
            if matches!(
                pr_state,
                aidp_tickets::models::enums::pr_state::PrState::Merged
                    | aidp_tickets::models::enums::pr_state::PrState::Closed
            ) {
                let head = PrHead::deserialize(&view).unwrap_or_default();
                let merged_oid = matches!(
                    pr_state,
                    aidp_tickets::models::enums::pr_state::PrState::Merged
                )
                .then_some(head.head_ref_oid.as_deref())
                .flatten();
                self.remove_ticket_worktree(&ticket.key, &ticket.service, merged_oid);
            }
        }
    }

    /// Announces the merge of a flow-owned ticket's PR; the flow's merge step moves the ticket itself.
    fn feed_flow_merge(&self, ticket: &model::Ticket, view: &Value) {
        let number = view
            .get(NUMBER_KEY)
            .and_then(Value::as_u64)
            .or_else(|| ticket.autopilot.pr.as_ref().and_then(|pr| pr.number));
        let Some(number) = number else {
            return;
        };
        let body = ActionBody {
            repo: ticket.service.clone(),
            number,
            result: InboxChangedEvent {},
            ticket: Some(ticket.key.clone()),
        };
        match serde_json::to_value(&body) {
            Ok(payload) => {
                self.bus.emit(EVENT_PR_MERGED, payload);
            }
            Err(e) => error!("cannot serialize pr.merged for {}: {e}", ticket.key),
        }
    }

    /// The shared opening of the session bus handlers: vault, `sessionId`, session, origin, store, ticket.
    /// Returns `None` at the first failing check; only dispatcher-owned ticket sessions are adopted.
    fn resolve_bus_event(&self, data: &Value) -> Option<ResolvedBusEvent> {
        let vault = self.vault_root.as_deref()?;
        let session_id = data[FIELD_SESSION_ID].as_str()?;
        let rec = self.sessions.get(session_id)?;
        let key = dispatcher_ticket_key(&rec.origin)?.to_string();
        let store = TicketStore::open(vault).ok()?;
        store.get(&key).ok()?;
        Some(ResolvedBusEvent { store, key, rec })
    }

    fn on_bus_event(&self, ev: &Value) {
        let ty = ev[FIELD_TYPE].as_str().unwrap_or("");
        let data = &ev[FIELD_DATA];
        match ty {
            EVENT_SESSION_ENDED => self.on_session_ended(data),
            SESSION_QUESTION_EVENT => self.on_session_question(data),
            SESSION_ANSWERED_EVENT => self.on_session_answered(data),
            EVENT_PR_MERGED => self.on_pr_merged(data),
            EVENT_TICKET_STATUS => self.on_ticket_status(data),
            EVENT_RATE_LIMIT | EVENT_USAGE_QUOTAS_UPDATED => self.on_quota_updated(data),
            _ => {}
        }
    }

    /// Re-evaluates a waiting dispatcher as soon as a live quota update arrives on the bus.
    fn on_quota_updated(&self, data: &Value) {
        if data["applied"].as_bool() == Some(true) {
            return;
        }
        if lock(&self.state).mode == Some(DispatcherMode::Waiting) {
            self.tick_local(TICK_REASON_QUOTA_UPDATED);
        }
    }

    /// A merged PR frees its ticket's worktree; the ticket is named by the event's `key`.
    fn on_pr_merged(&self, data: &Value) {
        if let Some(key) = data[FIELD_KEY].as_str() {
            self.release_worktree_of(key, None, ReleaseRule::MergedOid);
        }
    }

    /// A finished ticket (`done`, `cancelled`, or `blocked: pr-closed`) frees its worktree.
    fn on_ticket_status(&self, data: &Value) {
        let status = data["status"].as_str();
        if status == Some(Status::Cancelled.as_str()) {
            if let Some(key) = data[FIELD_KEY].as_str() {
                self.release_worktree_of(key, Some(Status::Cancelled), ReleaseRule::Local);
            }
        } else if status == Some(Status::Done.as_str()) {
            if let Some(key) = data[FIELD_KEY].as_str() {
                self.release_worktree_of(key, Some(Status::Done), ReleaseRule::MergedOid);
            }
        } else if status == Some(Status::Blocked.as_str()) {
            if let Some(key) = data[FIELD_KEY].as_str() {
                self.release_worktree_of(key, Some(Status::Blocked), ReleaseRule::PrClosedOnly);
            }
        }
    }

    /// Check and delete the worktree of ticket `key`; `required` guards against stale events.
    pub fn release_worktree_of(&self, key: &str, required: Option<Status>, rule: ReleaseRule) {
        let Some(vault) = self.vault_root.as_deref() else {
            return;
        };
        let Ok(store) = TicketStore::open(vault) else {
            return;
        };
        let Ok((ticket, _body, _extra)) = store.get(key) else {
            return;
        };
        if required.is_some_and(|status| status != ticket.status) {
            return;
        }
        if rule == ReleaseRule::PrClosedOnly
            && !releasable(ticket.status, ticket.autopilot.blocked_reason.as_deref())
        {
            return;
        }
        let merged_oid = if rule == ReleaseRule::MergedOid {
            self.projects.get(&ticket.service).and_then(|project| {
                aidp_gateway_sessions::changes::merged_pr_oid(
                    Path::new(&project.path),
                    &worktrees::branch_for(&ticket.key),
                )
            })
        } else {
            None
        };
        self.remove_ticket_worktree(&ticket.key, &ticket.service, merged_oid.as_deref());
    }

    /// Delete the worktree of `key` in the project registered as `service` when clean and pushed.
    fn remove_ticket_worktree(
        &self,
        key: &str,
        service: &str,
        merged_oid: Option<&str>,
    ) -> WorktreeRemoval {
        let (Some(project), Some(vault)) = (self.projects.get(service), self.vault_root.as_deref())
        else {
            return WorktreeRemoval::Absent;
        };
        let project_path = Path::new(&project.path);
        let repo = aidp_core::vault::repo_segment(project_path);
        let path = worktrees::worktree_path(vault, &repo, key);
        if !path.is_dir() {
            return WorktreeRemoval::Absent;
        }
        self.remove_worktree_at(project_path, &path, key, merged_oid)
    }

    /// Delete one worktree through [`worktrees::remove_with_merged_oid`], updating health.
    fn remove_worktree_at(
        &self,
        project_path: &Path,
        path: &Path,
        key: &str,
        merged_oid: Option<&str>,
    ) -> WorktreeRemoval {
        let result = worktrees::remove_with_merged_oid(
            self.worktree_ops.runner.as_ref(),
            self.worktree_ops.sleeper.as_ref(),
            project_path,
            path,
            key,
            merged_oid,
            &self.sessions.workspace_dirs(),
        );
        match result {
            Ok(()) => {
                health::clear_worktree_remove_failure(key);
                let payload = report_value(WorktreeRemovedEvent {
                    key,
                    salvaged_ref: None,
                });
                self.bus.emit("worktree.removed", payload);
                WorktreeRemoval::Removed(None)
            }
            Err(error) => {
                let failure = remove_failure(path, key, &error);
                self.report_remove_failure(&failure);
                WorktreeRemoval::Failed(failure)
            }
        }
    }

    /// Record a failed deletion for `GET /api/diagnostics` and publish `worktree.remove_failed`.
    fn report_remove_failure(&self, failure: &WorktreeRemoveFailure) {
        warn!(
            ticket_key = %failure.key,
            "worktree removal failed: {}",
            failure.error
        );
        health::record_worktree_remove_failure(failure.clone());
        self.bus
            .emit(WORKTREE_REMOVE_FAILED_EVENT, report_value(failure));
    }

    /// Delete every worktree whose ticket is done, cancelled, pr-closed or unknown when clean,
    /// then prune stale git registrations and merged local branches for every registered project.
    pub fn sweep_worktrees(&self) -> WorktreeSweepReport {
        let mut report = WorktreeSweepReport::default();
        let projects = self.projects.list();
        let merged_by_project: HashMap<String, Vec<(String, String)>> = projects
            .iter()
            .map(|project| {
                let merged = aidp_gateway_sessions::changes::merged_prs(Path::new(&project.path));
                (project.id.clone(), merged)
            })
            .collect();
        if let Some(vault) = self.vault_root.as_deref() {
            if let Ok(store) = TicketStore::open(vault) {
                let worktrees = worktree_dirs(vault);
                let held_keys: Vec<String> =
                    worktrees.iter().map(|(_, key, _)| key.clone()).collect();
                let (statuses, worktrees) = match store.statuses_of(&held_keys) {
                    Ok(statuses) => (statuses, worktrees),
                    Err(error) => {
                        tracing::warn!("worktree sweep skipped: {:#}", anyhow::Error::new(error));
                        Default::default()
                    }
                };
                for (repo, key, path) in worktrees {
                    let removable = match statuses.get(&key) {
                        None => true,
                        Some(Status::Blocked) => store.get(&key).is_ok_and(|(ticket, _, _)| {
                            let reason = ticket.autopilot.blocked_reason.as_deref();
                            releasable(Status::Blocked, reason)
                        }),
                        Some(&status) => releasable(status, None),
                    };
                    if !removable {
                        continue;
                    }
                    let Some(project) = self.projects.by_repo(&repo) else {
                        let failure = WorktreeRemoveFailure {
                            key,
                            path: path.to_string_lossy().to_string(),
                            error: format!("no project registered for repo {repo}"),
                            attempts: WORKTREE_MISSING_ATTEMPTS,
                        };
                        self.report_remove_failure(&failure);
                        report.failed.push(failure);
                        continue;
                    };
                    let branch = worktrees::branch_for(&key);
                    let merged_oid = merged_by_project.get(&project.id).and_then(|prs| {
                        prs.iter()
                            .find(|(name, _)| name == &branch)
                            .map(|(_, oid)| oid.as_str())
                    });
                    match self.remove_worktree_at(Path::new(&project.path), &path, &key, merged_oid)
                    {
                        WorktreeRemoval::Removed(salvaged_ref) => {
                            report.removed.push(SweptWorktree { key, salvaged_ref })
                        }
                        WorktreeRemoval::Failed(failure) => report.failed.push(failure),
                        WorktreeRemoval::Absent => {}
                    }
                }
            }
        }
        for project in &projects {
            let project_path = Path::new(&project.path);
            worktrees::prune_worktrees(self.worktree_ops.runner.as_ref(), project_path);
            let merged = merged_by_project
                .get(&project.id)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let deleted = worktrees::sweep_merged_branches(
                self.worktree_ops.runner.as_ref(),
                project_path,
                merged,
            );
            if !deleted.is_empty() {
                info!(project = %project.id, count = deleted.len(), branches = ?deleted, "pruned merged local branches");
            }
        }
        report
    }

    fn on_session_ended(&self, data: &Value) {
        let Some(ResolvedBusEvent { store, key, rec }) = self.resolve_bus_event(data) else {
            return;
        };
        // A session the ticket no longer names (an earlier attempt, one cancelled at the gate
        // timeout) has nothing left to say about it.
        let named = store
            .get(&key)
            .ok()
            .and_then(|(ticket, _, _)| ticket.autopilot.session_id);
        if named.as_deref() != Some(rec.id.as_str()) {
            self.tick(TICK_REASON_SESSION_ENDED);
            return;
        }

        let pr = self.find_pr(&rec.cwd, rec.workflow_run_id.as_deref(), &key);
        let outcome = match rec.status {
            SessionStatus::Done => lifecycle::SessionOutcome::Done,
            SessionStatus::Cancelled => lifecycle::SessionOutcome::Cancelled,
            _ => lifecycle::SessionOutcome::Failed {
                rate_limited: self.session_looks_rate_limited(&rec, &store.config().budget),
            },
        };
        let ticket = match self.end_ticket(&store, &key, outcome, pr, true) {
            Ok(Some(ticket)) => ticket,
            Ok(None) => {
                self.tick(TICK_REASON_SESSION_ENDED);
                return;
            }
            Err(e) => {
                error!("cannot save {key} after session.ended: {e}");
                return;
            }
        };

        self.learn_reserve(&store, &ticket, &rec);

        self.tick(TICK_REASON_SESSION_ENDED);
    }

    /// Whether a finished session looks like it died of a rate limit rather than a real failure.
    /// True on a rejected snapshot of its provider, a `rate_limit_patterns` text, or a non-zero exit at 5h saturation.
    fn session_looks_rate_limited(
        &self,
        rec: &aidp_gateway_base::models::session_record::SessionRecord,
        budget_cfg: &aidp_tickets::config::BudgetConfig,
    ) -> bool {
        let snap = match rec.provider.as_deref() {
            Some(provider) => self.sessions.provider_rate_limit(provider),
            None => self.sessions.rate_limit(),
        };

        if snap.as_ref().map(|s| s.status.as_str()) == Some("rejected") {
            return true;
        }

        if let Some(text) = &rec.last_text {
            let lower = text.to_lowercase();
            if budget_cfg
                .rate_limit_patterns
                .iter()
                .any(|p| lower.contains(&p.to_lowercase()))
            {
                return true;
            }
        }

        if let Some(code) = rec.exit_code {
            if code != 0 {
                let now_s = now_ms() / 1000;
                if snap
                    .as_ref()
                    .and_then(|s| s.five_hour.as_ref())
                    .is_some_and(|w| w.is_saturated(budget_cfg.max_utilization_5h, now_s))
                {
                    return true;
                }
            }
        }

        false
    }

    /// Feed `BudgetStats` from the before/after rate-limit snapshots of one dispatcher session.
    /// Best effort and guarded on `budget_cfg.learn`; failures are logged and never break `session.ended`.
    /// The snapshots are those of the shared account: a session that ran elsewhere teaches nothing.
    fn learn_reserve(
        &self,
        store: &TicketStore,
        ticket: &aidp_tickets::model::Ticket,
        rec: &aidp_gateway_base::models::session_record::SessionRecord,
    ) {
        let budget_cfg = &store.config().budget;
        if !budget_cfg.learn {
            return;
        }
        let on_shared_account =
            |record: &aidp_gateway_base::models::session_record::SessionRecord| {
                record.provider.as_deref().is_none_or(|provider| {
                    self.sessions.provider_on_subscription(provider)
                        && !self.sessions.provider_is_isolated_subscription(provider)
                })
            };
        if !on_shared_account(rec) {
            return;
        }
        let Some(template) = ticket.template.clone() else {
            return;
        };

        let started_at_ms = millis_of(&rec.started_at).unwrap_or(0);
        let now = now_ms();

        let history = self.sessions.rate_limit_history(0);

        let before = history
            .iter()
            .find(|s| s.observed_at <= started_at_ms)
            .map(to_rate_snapshot);

        let after = history
            .first()
            .filter(|s| {
                s.five_hour
                    .as_ref()
                    .is_some_and(|w| w.resets_at * 1000 > now)
            })
            .map(to_rate_snapshot);

        let (Some(before), Some(after)) = (before, after) else {
            return;
        };

        let concurrency = self
            .sessions
            .live()
            .iter()
            .filter(|r| dispatcher_ticket_key(&r.origin).is_some() && on_shared_account(r))
            .count() as f64
            + 1.0;

        let sample = budget::Sample {
            before,
            after,
            concurrency,
        };

        let Some(vault) = self.vault_root.as_deref() else {
            return;
        };
        let mut stats = budget::BudgetStats::load(vault);
        if !stats.record(&template, &sample, now) {
            return;
        }
        if let Err(e) = stats.save(vault) {
            error!("cannot save budget-stats.json: {e}");
        }
    }

    fn on_session_question(&self, data: &Value) {
        let Some(ResolvedBusEvent { store, key, rec }) = self.resolve_bus_event(data) else {
            return;
        };
        let Ok((ticket, _, _)) = store.get(&key) else {
            return;
        };
        let session_id = rec.id.as_str();

        let cfg = store.config().dispatcher.clone();
        if let Some(started_at) = ticket.autopilot.started_at {
            let hours = (SystemClock.now_utc() - started_at).num_hours();
            if hours >= i64::from(cfg.gate_timeout_hours) {
                let _ = self.sessions.cancel(session_id);
                let blocked = store.update_with(&key, |fresh, _, _| {
                    let event = guard_and_build_event(
                        "cannot block after gate-timeout",
                        &fresh.key,
                        fresh.status,
                        Status::Blocked,
                        GATE_TIMEOUT_REASON.to_string(),
                        Some(session_id.to_string()),
                    );
                    if event.is_some() {
                        fresh.status = Status::Blocked;
                        fresh.autopilot.blocked_reason = Some(GATE_TIMEOUT_REASON.to_string());
                        fresh.autopilot.session_id = None;
                    }
                    Ok(event)
                });
                match blocked {
                    Ok((ticket, Some(event))) => {
                        ledger::append(store.vault_root(), &event);
                        emit_ticket_status(&self.bus, &key, ticket.status.as_str());
                    }
                    Ok((_, None)) => {}
                    Err(e) => error!("cannot save {key} after gate-timeout: {e}"),
                }
                return;
            }
        }

        let run_dir =
            aidp_gateway_sessions::runs::resolve_run(&rec.cwd, rec.workflow_run_id.as_deref())
                .map(|r| r.run_dir);
        let stage = run_dir
            .as_deref()
            .and_then(aidp_gateway_sessions::runs::pending_gate_stage)
            .or_else(|| parse_stage_from_question_text(data))
            .unwrap_or_else(|| "?".to_string());

        let (ticket, event) =
            match store.update_with(&key, |fresh, _, _| Ok(lifecycle::on_gate(fresh, &stage))) {
                Ok((ticket, Some(event))) => (ticket, event),
                Ok((_, None)) => return,
                Err(e) => {
                    error!("cannot save {key} after gate: {e}");
                    return;
                }
            };
        ledger::append(store.vault_root(), &event);
        emit_ticket_status(&self.bus, &key, ticket.status.as_str());
    }

    fn on_session_answered(&self, data: &Value) {
        let Some(ResolvedBusEvent { store, key, rec: _ }) = self.resolve_bus_event(data) else {
            return;
        };

        let (ticket, event) =
            match store.update_with(&key, |fresh, _, _| Ok(lifecycle::on_gate_answered(fresh))) {
                Ok((ticket, Some(event))) => (ticket, event),
                Ok((_, None)) => return,
                Err(e) => {
                    error!("cannot save {key} after gate-answered: {e}");
                    return;
                }
            };
        ledger::append(store.vault_root(), &event);
        emit_ticket_status(&self.bus, &key, ticket.status.as_str());
    }
}

#[cfg(test)]
#[path = "../tests/unit/dispatcher_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/dispatcher_launch_tests.rs"]
mod launch_tests;

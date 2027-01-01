//! Sessions: each pipeline execution is a headless agent process run by an `AgentProvider`.
//! Records persist across restarts; a session found `running` at boot is marked `orphaned`.

use crate::models::constants::hosted_permission;
use crate::models::constants::session_log::SESSIONS_LOG_TARGET;
use crate::models::enums::session_profile::SessionProfile;
use crate::models::enums::{
    session_effect::SessionEffect, session_event::SessionEvent, session_reject::SessionReject,
};
use crate::models::launch_provider::LaunchProvider;
use crate::models::routing_state::RoutingState;
use crate::models::session_machine_state::SessionMachineState;
use crate::models::{log_session_event::LogSessionEvent, user_message_event::UserMessageEvent};
use crate::projects::Projects;
use crate::queue::{Admission, WriterLane};
use crate::session_context::{context_usage, record_compaction};
use crate::session_machine::SessionMachine;
use crate::workspace_resolver::project_workspace;
use crate::worktrees;
use aidp_agents::config::{BUILTIN_PROVIDERS, LEGACY_PROVIDER};
use aidp_agents::identifier::is_safe_identifier;
use aidp_agents::models::constants::child_process::INPUT_CLOSED_MESSAGE;
use aidp_agents::models::constants::routing::AUTO_PROVIDER;
use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::session_event::{question_event, session_event, split_images};
use aidp_agents::{
    models::{agent_spec::AgentSpec, enums::agent_error::AgentError},
    routing::resolve_screened,
    AgentAnswer, AgentControl, AgentEvent, AgentImage, AgentProvider, ExitReason, ProvidersConfig,
    ResolveRequest, RouteKind, RouteRequest,
};
use aidp_core::models::constants::run_inputs::INPUT_FEATURE;
use aidp_core::models::enums::{AgentRole, EffortLevel};
use aidp_core::process_runner::ProcessRunner;
use aidp_core::skills::skill_root;
#[cfg(test)]
use aidp_core::{models::process::ProcessSpec, process_runner::SpawnedChild};
use aidp_fsm::Machine;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::ids::new_id;
use aidp_gateway_base::models::constants::bus_events::{
    SESSION_ANSWERED_EVENT, SESSION_DEQUEUED_EVENT, SESSION_QUESTION_EVENT,
    WORKTREE_REMOVE_FAILED_EVENT,
};
use aidp_gateway_base::models::constants::engine::{ENGINE_PROMPT, ENGINE_WORKFLOW};
use aidp_gateway_base::models::constants::http_api::SESSION_NOT_FOUND;
use aidp_gateway_base::models::constants::pr_workspace_holder::{
    HOLDER_SESSION_PREFIX, HOLDER_WORKFLOW_STAGE,
};
use aidp_gateway_base::models::constants::session_sql::{
    DEFAULT_SEARCH_LIMIT, EVENTS_FILE_SUFFIX, SESSION_PURGE_BATCH,
};
use aidp_gateway_base::models::enums::dequeue_reason::DequeueReason;
#[cfg(test)]
use aidp_gateway_base::models::enums::session_kind::SessionKind;
use aidp_gateway_base::models::enums::session_status::SessionStatus;
use aidp_gateway_base::models::enums::workspace_kind::WorkspaceKind;
use aidp_gateway_base::models::queued_launch::QueuedLaunch;
use aidp_gateway_base::models::session_query::SessionQuery;
use aidp_gateway_base::models::workspace::Workspace;
use aidp_gateway_base::models::{
    api_refusal::ApiRefusal, event_cursor::EventCursor, project_ref::ProjectRef,
    workspace_request::WorkspaceRequest,
};
use aidp_gateway_base::observability::{FIELD_SESSION_ID, FIELD_TICKET_KEY};
use aidp_gateway_base::store::{ensure_dir, read_jsonl, read_jsonl_page};
use aidp_gateway_base::time::{now_iso, now_ms};
use aidp_util::env::{AUTO_APPROVE_GATES_ENV, MAX_CHAIN_DEPTH_ENV, SKILL_ROOT_ENV};
use aidp_util::sync::lock;
use anyhow::{anyhow, bail, Context};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tracing::{error, info, warn};

const ENGINE_V4: &str = "v4";
const AUTO_TITLE_MAX_CHARS: usize = 60;
const INITIAL_PROMPT_FAILED: &str = "Failed to send initial prompt";
const HELD_MESSAGE_LOST: &str = "Message not sent: the session ended before it could be delivered";
const HELD_MESSAGE_SEPARATOR: &str = "\n\n";
const ATTACHMENTS_FIELD: &str = "attachments";
const MISSING_RESUME_ID_MESSAGE: &str = "resumeFrom is required when external is true";
/// Bus event published once a ticket worktree is ready for a session.
pub const EVENT_WORKTREE_CREATED: &str = "worktree.created";
/// Launch warning when a worktree was requested but no vault is configured.
pub const WARNING_WORKTREE_NO_VAULT: &str = "worktree-unavailable: no vault";
/// Joins the parts of a model id such as `auto:smart`.
const MODEL_PART_SEPARATOR: char = ':';
const AGENT_EVENT_WAIT_TIMEOUT: Duration = Duration::from_millis(250);
/// Most text kept of the streamed message when looking for cited image paths.
const MAX_MESSAGE_TEXT_BYTES: usize = 64 * 1024;
/// Days of sessions the share of a rate-limit window reads (the longest window is seven).
const WINDOW_LOOKBACK_DAYS: i64 = 8;
pub const EVENT_RATE_LIMIT: &str = "gateway.rate_limit";
const EVENT_WORKFLOW_PROGRESS: &str = "session.workflow_progress";
const EVENT_TURN_END: &str = "session.turn_end";
const EVENT_CHANGES: &str = "session.changes";
/// Bus event emitted when a session ends.
pub const EVENT_SESSION_ENDED: &str = "session.ended";
/// Set to `true` on a `session.ended` whose session is stopped only to start again.
pub const SESSION_RELAUNCHING_KEY: &str = "relaunching";
const EVENT_STARTED: &str = "session.started";
const EVENT_UPDATED: &str = "session.updated";
const EVENT_PURGED: &str = "sessions.purged";
const INTERRUPTED_LOG: &str = "[interrupted by user]\n";
const SYSTEM_STREAM: &str = "system";
const TAKEN_OVER_LOG: &str = "[taken over by user]\n";
const HANDED_BACK_LOG: &str = "[handed back to the run]\n";
const NOT_AUTOMATIC: &str = "session is not run by a workflow, or already taken over";
const NOT_TAKEN_OVER: &str = "session is not taken over";
const STILL_STARTING: &str = "session is still starting";
const NO_RESULT_TEXT: &str = "(no result text)";
/// Appended to `queue.json` once its entries became queued sessions.
const QUEUE_IMPORTED_SUFFIX: &str = ".imported";
pub(crate) const QUEUED_SESSION_GONE: &str = "queued session is no longer waiting";
const QUEUE_ROW_UNUSABLE: &str = "the queued launch has no usable replay data";
const LAUNCH_NOT_SAVED: &str = "the session launch could not be saved";

use aidp_gateway_base::models::{rate_limit_info::RateLimitInfo, session_record::SessionRecord};

/// Gate names an HTTP caller of `POST /api/sessions` may self-approve via `auto_approve_gates`.
/// Enforced in `http.rs` only; trusted in-process callers may pass the `*` wildcard.
pub const SELF_APPROVABLE_GATES_FROM_HTTP: &[&str] = &["pr"];

/// Runs once, after the session `rec` ended and its `session.ended` event was published.
pub type SessionEndHook = Box<dyn FnOnce(&SessionRecord) + Send>;

struct Live {
    /// Messages the agent refused during its turn, sent together when that turn ends.
    held: Mutex<Vec<(String, Vec<AgentImage>)>>,
    /// `None` once the event thread saw the agent exit; cancel is then a no-op.
    handle: Mutex<Option<Arc<dyn AgentControl>>>,
    events: Mutex<crate::models::event_window::EventWindow>,
    open_subagents: Mutex<HashMap<String, usize>>,
    log: Mutex<crate::models::event_log::EventLog>,
    last_turn_error: AtomicBool,
    /// The text the last turn failed with, kept only while that turn is the last one; never assistant text.
    provider_error: Mutex<Option<String>>,
    /// Workflow run ids already tailed, so a resume never spawns a second watcher.
    workflow_runs: Mutex<HashSet<String>>,
    /// Set at session end to retire every watcher thread of this session.
    workflow_stop: Arc<AtomicBool>,
    /// Image paths already raised for the message being streamed, cleared with `message_text`.
    image_paths: Mutex<HashSet<String>>,
    /// The text of the message being streamed (parent tool use, text), cleared by any other event.
    message_text: Mutex<(Option<String>, String)>,
    permission_requests: Mutex<
        std::collections::VecDeque<
            crate::models::hosted_permission_request::HostedPermissionRequest,
        >,
    >,
    question_queue: Mutex<crate::models::question_queue::QuestionQueue>,
}

pub struct SessionManager {
    dir: PathBuf,
    /// The gateway state dir — the PARENT of `dir` (the `state_dir` argument
    /// of `load`). Where the rate-limit history and the queue file live.
    state_dir: PathBuf,
    /// The records that are not final (queued or running) plus none of the past ones: the
    /// rest live in the `sessions` table.
    index: Mutex<HashMap<String, Arc<SessionRecord>>>,
    /// One lock per session id with a transition in flight, so SQLite work runs outside `index`.
    id_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    database: Arc<aidp_state::db::StateDb>,
    live: Mutex<HashMap<String, Arc<Live>>>,
    bus: Arc<Bus>,
    projects: Arc<Projects>,
    rate_limit: Mutex<Option<RateLimitInfo>>,
    queue: Arc<crate::queue::Queue>,
    /// Makes 'project already running?' and 'record the launch' atomic in `start`.
    admission: Mutex<()>,
    /// Workspace keys reserved by writers that are not sessions, with the stage name when known.
    held_workspaces: Mutex<HashMap<String, Option<String>>>,
    /// Shared-writer group of each live session, by session id.
    session_writer_groups: Mutex<HashMap<String, String>>,
    /// One-shot callbacks run when the session of that id ends.
    end_hooks: Mutex<HashMap<String, SessionEndHook>>,
    /// Set once `shutdown` starts: `start` refuses launches and no queued launch replays.
    shutting_down: AtomicBool,
    /// Sessions being stopped and started again under their own id; their stream stays open meanwhile.
    relaunching: Mutex<HashSet<String>>,
    /// Source of agent child processes; tests inject a scripted runner.
    runner: Arc<dyn ProcessRunner>,
    /// Agent providers by id; the built-in ones are registered by default.
    providers: Mutex<BTreeMap<String, Arc<dyn AgentProvider>>>,
    /// Provider defaults and tier-to-model mapping; empty unless injected.
    providers_config: Mutex<ProvidersConfig>,
    /// Why config.json's providers or routing could not be read; launches that depend on them are refused while set.
    providers_error: Mutex<Option<String>>,
    /// Cooldowns, per-provider rate limits and auto-routed sessions, see `session_routing.rs`.
    routing: Mutex<RoutingState>,
    runtime_environment: Mutex<Option<BTreeMap<String, String>>>,
    mcp_configurations: Arc<crate::models::mcp_configuration_registry::McpConfigurationRegistry>,
    mcp_hub: crate::mcp_hub_store::McpHubStore,
    /// Set by the daemon; without it every launch gets the hub.
    mcp_catalog: std::sync::OnceLock<crate::models::mcp_catalog_reader::McpCatalogReader>,
}

#[path = "session_routing.rs"]
mod session_routing;

#[path = "session_providers.rs"]
mod session_providers;
use session_providers::load_providers_config;

#[path = "session_queue.rs"]
mod session_queue;
use session_queue::import_queue_file;

#[path = "session_workspace.rs"]
mod session_workspace;
pub(crate) use session_workspace::workspace_key_of;
use session_workspace::ResolvedWorkspace;

#[path = "session_lifecycle.rs"]
mod session_lifecycle;

#[path = "session_control.rs"]
mod session_control;
use session_control::apply_machine;

#[path = "session_launch_input.rs"]
mod session_launch_input;
#[cfg(test)]
use session_launch_input::{auto_title, resolve_cap};
use session_launch_input::{
    build_prompt, launch_permission_mode, parse_attachments, resolve_title,
};
pub use session_launch_input::{
    decide_chain, inherit_budget, max_chain_depth, validate_effort, validate_model,
    validate_permission_mode, ChainDecision, EFFORTS, MAX_CHAIN_DEPTH,
};

#[path = "session_launch.rs"]
mod session_launch;

#[path = "session_relaunch.rs"]
mod session_relaunch;

#[path = "session_query.rs"]
mod session_query;
#[cfg(test)]
use session_query::matches_q;
pub use session_query::render_markdown;
#[path = "session_agent_events.rs"]
mod session_agent_events;
use session_agent_events::agent_answers;

/// The state database of `state_dir`; an error naming the file when it cannot be opened.
fn open_database(state_dir: &Path) -> anyhow::Result<Arc<aidp_state::db::StateDb>> {
    let file = aidp_state::paths::db_path(state_dir);
    aidp_state::db::StateDb::shared(&file).with_context(|| {
        format!(
            "the state database {} cannot be opened: sessions would not persist",
            file.display()
        )
    })
}

impl SessionManager {
    /// The process runner used for agent launches and probes.
    pub fn runner(&self) -> &dyn ProcessRunner {
        &*self.runner
    }

    /// Load with the production process runner, which spawns the real
    /// agent CLI. Fails when the state database cannot be opened.
    pub fn try_load(
        state_dir: &Path,
        bus: Arc<Bus>,
        projects: Arc<Projects>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::try_load_with_user_config(
            state_dir,
            bus,
            projects,
            crate::builtin_providers::production_runner(),
        )
    }

    /// [`SessionManager::try_load`] with an injected runner: the user's providers config is read.
    pub fn try_load_with_user_config(
        state_dir: &Path,
        bus: Arc<Bus>,
        projects: Arc<Projects>,
        runner: Arc<dyn ProcessRunner>,
    ) -> anyhow::Result<Arc<Self>> {
        let (config, refused) = load_providers_config();
        let manager = Self::try_load_with_runner(state_dir, bus, projects, runner)?
            .with_providers_config(config);
        *lock(&manager.providers_error) = refused;
        Ok(manager)
    }

    /// [`SessionManager::try_load`] for callers with no way to report an error (tests);
    /// panics with the database error rather than keeping sessions in memory.
    pub fn load(state_dir: &Path, bus: Arc<Bus>, projects: Arc<Projects>) -> Arc<Self> {
        Self::try_load(state_dir, bus, projects).unwrap_or_else(|error| panic!("{error:#}"))
    }

    /// [`SessionManager::try_load_with_runner`] that panics with the database error.
    pub fn load_with_runner(
        state_dir: &Path,
        bus: Arc<Bus>,
        projects: Arc<Projects>,
        runner: Arc<dyn ProcessRunner>,
    ) -> Arc<Self> {
        Self::try_load_with_runner(state_dir, bus, projects, runner)
            .unwrap_or_else(|error| panic!("{error:#}"))
    }

    /// Load with an injected [`ProcessRunner`], so a session runs with no agent CLI on `PATH`.
    pub fn try_load_with_runner(
        state_dir: &Path,
        bus: Arc<Bus>,
        projects: Arc<Projects>,
        runner: Arc<dyn ProcessRunner>,
    ) -> anyhow::Result<Arc<Self>> {
        let dir = state_dir.join("sessions");
        ensure_dir(&dir);
        let database = open_database(state_dir)?;
        match crate::session_db::import_directory(&database, &dir) {
            Ok(Some(imported)) => info!("imported {imported} legacy session record(s)"),
            Ok(None) => {}
            Err(error) => warn!("legacy sessions not imported: {error:#}"),
        }
        import_queue_file(&database, state_dir, &projects);
        let usable: Option<HashSet<String>> = crate::session_db::queued_launches(&database)
            .map_err(|error| error!("queued sessions left untouched at boot: {error}"))
            .ok()
            .map(|entries| entries.into_iter().map(|entry| entry.id).collect());
        let unusable = |id: &str| usable.as_ref().is_some_and(|ids| !ids.contains(id));
        let mut index = HashMap::new();
        let open = crate::session_db::open_records(&database)
            .map_err(|error| error!("open sessions not loaded: {error:#}"))
            .unwrap_or_default();
        for mut rec in open {
            if rec.status == SessionStatus::Queued && unusable(&rec.id) {
                error!(
                    "queued session {} failed at boot: {QUEUE_ROW_UNUSABLE}",
                    rec.id
                );
                rec.last_text = Some(QUEUE_ROW_UNUSABLE.to_string());
                let previous = rec.status;
                if apply_machine(&mut rec, SessionEvent::LaunchFailed).is_ok() {
                    let event = SessionEvent::LaunchFailed;
                    if let Err(error) =
                        crate::session_db::save_transition(&database, &rec, previous, event)
                    {
                        error!("cannot save session {}: {error:#}", rec.id);
                    }
                    bus.emit(EVENT_UPDATED, Self::summary(&rec));
                }
                continue;
            }
            if rec.status.is_live() {
                let event = SessionEvent::DaemonRestarted { resumable: false };
                let previous = rec.status;
                if apply_machine(&mut rec, event).is_ok() {
                    let saved =
                        crate::session_db::save_transition(&database, &rec, previous, event);
                    if let Err(error) = saved {
                        error!("cannot save session {}: {error:#}", rec.id);
                    }
                    bus.emit(EVENT_UPDATED, Self::summary(&rec));
                }
                continue;
            }
            index.insert(rec.id.clone(), Arc::new(rec));
        }
        match crate::session_db::delete_orphan_queue_rows(&database) {
            Ok(0) => {}
            Ok(count) => warn!("{count} queue row(s) without a session deleted at boot"),
            Err(error) => warn!("orphan queue rows not deleted: {error:#}"),
        }
        let rows = crate::session_db::queue_row_ids(&database)
            .map_err(|error| warn!("queue rows not checked at boot: {error}"))
            .unwrap_or_default();
        for id in rows {
            if unusable(&id) {
                warn!("queue row of session {id} deleted at boot: its session is not queued or unreadable");
                let _ = crate::session_db::delete_queue_row(&database, &id);
            }
        }
        info!("{} open session(s) loaded", index.len());
        let rate_limit = crate::usage::latest_live_snapshot(state_dir, now_ms());
        info!(
            "{}",
            if rate_limit.is_some() {
                "restored a still-live 5h rate-limit window from history"
            } else {
                "no still-live 5h rate-limit window in history; utilization guard starts unarmed until the next rate_limit_event"
            }
        );
        let queue = Arc::new(crate::queue::Queue::load(database.clone(), bus.clone()));
        let providers = crate::builtin_providers::builtin_providers(
            runner.clone(),
            &ProvidersConfig::default(),
        );
        let seeded_rate_limits = rate_limit
            .iter()
            .map(|info| (LEGACY_PROVIDER.to_string(), info.clone()))
            .collect();
        let manager = Arc::new(SessionManager {
            dir,
            state_dir: state_dir.to_path_buf(),
            index: Mutex::new(index),
            id_locks: Mutex::new(HashMap::new()),
            database,
            live: Mutex::new(HashMap::new()),
            bus,
            projects,
            rate_limit: Mutex::new(rate_limit),
            queue,
            admission: Mutex::new(()),
            held_workspaces: Mutex::new(HashMap::new()),
            session_writer_groups: Mutex::new(HashMap::new()),
            end_hooks: Mutex::new(HashMap::new()),
            shutting_down: AtomicBool::new(false),
            relaunching: Mutex::new(HashSet::new()),
            runner,
            providers: Mutex::new(providers),
            providers_config: Mutex::new(ProvidersConfig::default()),
            providers_error: Mutex::new(None),
            routing: Mutex::new(RoutingState {
                cooldowns: crate::routing::load_cooldowns(state_dir, now_ms()),
                rate_limits: seeded_rate_limits,
                ..RoutingState::default()
            }),
            runtime_environment: Mutex::new(None),
            mcp_configurations: Arc::new(Default::default()),
            mcp_hub: crate::mcp_hub_store::McpHubStore::new(state_dir),
            mcp_catalog: Default::default(),
        });
        Ok(manager)
    }

    /// Drops the prompt, inputs, journal and event file of unpinned sessions that ended over `gateway.detail_retention_days` ago (`0`: none); the summary row stays. Bounded to `SESSION_PURGE_BATCH` per call, returns how many.
    pub fn purge_old_details(&self) -> usize {
        let Some(cutoff) = aidp_gateway_base::retention::detail_cutoff() else {
            return 0;
        };
        let cutoff = aidp_util::time::iso_millis(cutoff);
        match crate::session_db::purge_details(&self.database, &cutoff, SESSION_PURGE_BATCH) {
            Ok(ids) => {
                for id in &ids {
                    aidp_gateway_base::purge_paths::remove_file(
                        &self.events_file(id),
                        id,
                        EVENTS_FILE_SUFFIX,
                    );
                    self.remove_attachments(id);
                }
                if !ids.is_empty() {
                    info!("purged the detail of {} old session(s)", ids.len());
                }
                ids.len()
            }
            Err(error) => {
                warn!("old session detail not purged: {error:#}");
                0
            }
        }
    }

    /// Drops the lines of the routing decision log older than `gateway.detail_retention_days` (`0`: none) and the oldest beyond the size bound; returns how many went.
    pub fn purge_routing_log(&self) -> usize {
        let cutoff = aidp_gateway_base::retention::detail_cutoff().map(aidp_util::time::iso_millis);
        crate::routing::prune_decisions(&self.state_dir, cutoff.as_deref())
    }
}

#[cfg(test)]
#[path = "../tests/unit/sessions_tests.rs"]
mod sessions_tests;

#[cfg(test)]
#[path = "../tests/unit/session_transition_tests.rs"]
mod session_transition_tests;

#[cfg(test)]
#[path = "../tests/unit/hosted_permissions_tests.rs"]
mod hosted_permissions_tests;

#[cfg(test)]
#[path = "../tests/unit/worktree_admission_tests.rs"]
mod worktree_admission_tests;

#[cfg(test)]
#[path = "../tests/unit/session_fake_provider_tests.rs"]
mod session_fake_provider_tests;

#[cfg(test)]
#[path = "../tests/unit/session_shutdown_tests.rs"]
mod session_shutdown_tests;

#[cfg(test)]
#[path = "../tests/unit/session_restart_tests.rs"]
mod session_restart_tests;

#[cfg(test)]
#[path = "../tests/unit/session_resume_tests.rs"]
mod session_resume_tests;

#[cfg(test)]
#[path = "../tests/unit/session_relaunch_tests.rs"]
mod session_relaunch_tests;

#[cfg(test)]
#[path = "../tests/unit/session_agent_contract_tests.rs"]
mod session_agent_contract_tests;

#[cfg(test)]
#[path = "../tests/unit/session_project_tests.rs"]
mod session_project_tests;

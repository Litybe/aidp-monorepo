//! Sessions: each pipeline execution is a headless agent process run by an `AgentProvider`.
//! Records persist across restarts; a session found `running` at boot is marked `orphaned`.

use crate::bus::Bus;
use crate::ids::new_id;
use crate::models::constants::engine::ENGINE_WORKFLOW;
use crate::models::constants::hosted_permission;
use crate::models::constants::pr_workspace_holder::{HOLDER_SESSION_PREFIX, HOLDER_WORKFLOW_STAGE};
use crate::models::constants::session_sql::{
    DEFAULT_SEARCH_LIMIT, EVENTS_FILE_SUFFIX, SESSION_PURGE_BATCH,
};
pub use crate::models::enums::OriginKind;
use crate::models::enums::SessionProfile;
use crate::models::enums::WorkspaceKind;
use crate::models::enums::{PermissionMode, SessionEventKind, SessionKind, SessionStatus};
use crate::models::enums::{SessionEffect, SessionEvent, SessionReject};
use crate::models::launch_provider::LaunchProvider;
use crate::models::routing_state::RoutingState;
use crate::models::SessionMachineState;
use crate::models::SessionQuery;
use crate::models::Workspace;
use crate::models::{
    AgentTask, ApiRefusal, ContextUsage, EventCursor, LogSessionEvent, ProjectRef,
    UserMessageEvent, WorkspaceRequest,
};
use crate::observability::{FIELD_SESSION_ID, FIELD_TICKET_KEY};
use crate::paths::{skill_generation, skill_root};
use crate::projects::Projects;
use crate::queue::{Admission, QueuedLaunch, WriterLane};
use crate::session_context::{context_usage, record_compaction};
use crate::session_machine::SessionMachine;
use crate::store::{ensure_dir, read_jsonl, read_jsonl_page};
use crate::sync::lock;
use crate::time::{now_iso, now_ms};
use crate::worktrees;
use aidp_agents::config::{BUILTIN_PROVIDERS, LEGACY_PROVIDER};
use aidp_agents::identifier::is_safe_identifier;
use aidp_agents::models::constants::routing::AUTO_PROVIDER;
use aidp_agents::{
    resolve_screened, AgentAnswer, AgentControl, AgentError, AgentEvent, AgentProvider, AgentSpec,
    ExitReason, ProvidersConfig, ResolveRequest, RouteKind, RouteRequest,
};
use aidp_core::models::enums::AgentRole;
use aidp_core::process_runner::ProcessRunner;
#[cfg(test)]
use aidp_core::process_runner::{ProcessSpec, SpawnedChild};
use aidp_fsm::Machine;
use anyhow::{anyhow, bail, Context};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tracing::{error, info, warn};

const ENGINE_PROMPT: &str = "prompt";
const ENGINE_V4: &str = "v4";
const FIELD_KEY: &str = "key";
const FIELD_RESUMED: &str = "resumed";
const FIELD_PROJECT: &str = "project";
const FIELD_PATH: &str = "path";
const FIELD_BRANCH: &str = "branch";
const FIELD_REUSED: &str = "reused";
const FEATURE_INPUT: &str = "feature";
const AUTO_TITLE_MAX_CHARS: usize = 60;
const INPUT_CLOSED: &str = "session input closed";
const INITIAL_PROMPT_FAILED: &str = "Failed to send initial prompt";
const ATTACHMENTS_FIELD: &str = "attachments";
const MISSING_RESUME_ID_MESSAGE: &str = "resumeFrom is required when external is true";
/// Bus event published once a ticket worktree is ready for a session.
pub const EVENT_WORKTREE_CREATED: &str = "worktree.created";
/// Environment entry naming the only branch an autonomous session may push to.
pub const ALLOWED_PUSH_BRANCH_ENV: &str = "AIDP_ALLOWED_PUSH_BRANCH";
/// Launch warning when a worktree was requested but no vault is configured.
pub const WARNING_WORKTREE_NO_VAULT: &str = "worktree-unavailable: no vault";
const FIELD_PERMISSION_MODE: &str = "permissionMode";
const EFFORT_LOW: &str = "low";
const EFFORT_MEDIUM: &str = "medium";
const EFFORT_HIGH: &str = "high";
const EFFORT_XHIGH: &str = "xhigh";
const EFFORT_MAX: &str = "max";
const MAX_CHAIN_DEPTH_ENV: &str = "AIDP_MAX_CHAIN_DEPTH";
const SKILL_ROOT_ENV: &str = "AIDP_SKILL_ROOT";
const AUTO_APPROVE_GATES_ENV: &str = "AIDP_AUTO_APPROVE_GATES";
const AGENT_EVENT_WAIT_TIMEOUT: Duration = Duration::from_millis(250);
/// Days of sessions the share of a rate-limit window reads (the longest window is seven).
const WINDOW_LOOKBACK_DAYS: i64 = 8;
const INIT_SUBTYPE: &str = "init";
const DEFAULT_TOOL_NAME: &str = "tool";
const EVENT_RATE_LIMIT: &str = "gateway.rate_limit";
const EVENT_WORKFLOW_PROGRESS: &str = "session.workflow_progress";
const EVENT_QUESTION: &str = "session.question";
const EVENT_TURN_END: &str = "session.turn_end";
const EVENT_CHANGES: &str = "session.changes";
/// Bus event emitted when a session ends.
pub const EVENT_SESSION_ENDED: &str = "session.ended";
const EVENT_DEQUEUED: &str = "session.dequeued";
const EVENT_STARTED: &str = "session.started";
const EVENT_UPDATED: &str = "session.updated";
const EVENT_ANSWERED: &str = "session.answered";
const EVENT_PURGED: &str = "sessions.purged";
const DEQUEUE_FAILED: &str = "failed";
const DEQUEUE_STARTED: &str = "started";
const DEQUEUE_CANCELLED: &str = "cancelled";
const INTERRUPTED_LOG: &str = "[interrupted by user]\n";
const SYSTEM_STREAM: &str = "system";
const NO_RESULT_TEXT: &str = "(no result text)";
/// Appended to `queue.json` once its entries became queued sessions.
const QUEUE_IMPORTED_SUFFIX: &str = ".imported";
const QUEUED_SESSION_GONE: &str = "queued session is no longer waiting";
const QUEUE_ROW_UNUSABLE: &str = "the queued launch has no usable replay data";
const LAUNCH_NOT_SAVED: &str = "the session launch could not be saved";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Origin {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Origin {
    /// True when this origin's kind is exactly `kind`.
    pub fn is(&self, kind: OriginKind) -> bool {
        self.kind == kind.as_str()
    }

    pub fn new(kind: &str) -> Self {
        Origin {
            kind: kind.to_string(),
            r#ref: None,
            label: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_create: u64,
}

pub use aidp_agents::RateLimitWindow;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitInfo {
    pub status: String,
    pub is_using_overage: bool,
    pub five_hour: Option<RateLimitWindow>,
    pub seven_day: Option<RateLimitWindow>,
    pub observed_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PendingQuestion {
    pub tool_use_id: String,
    pub questions: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_request_id: Option<String>,
    /// The request of an `AskUserQuestion` asked through the permission channel: its answers reply to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_request_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_config_id: Option<String>,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_session_id: Option<String>,
    pub project_id: String,
    pub project_name: String,
    pub cwd: String,
    pub engine: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub prompt: String,
    pub permission_mode: String,
    /// The permission mode the agent reported when it started; it can differ from `permission_mode`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective_permission_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_budget_usd: Option<f64>,
    pub status: SessionStatus,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Legacy mirror of `providerSessionId`, still serialized for older clients and read from old rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claude_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    /// The daemon relaunched this session after a restart; it is never relaunched twice.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub resumed: bool,
    /// The CLI's cost *estimate* — informational on a subscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// `costUsd` when the daemon last relaunched the session: the CLI reports its cost per process.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_base_usd: Option<f64>,
    #[serde(default)]
    pub turns: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_question: Option<PendingQuestion>,
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation_run_id: Option<String>,
    /// Run id of the `aidp run start` envelope seen on the session stream; first one wins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_run_id: Option<String>,
    #[serde(default)]
    pub event_count: u64,
    #[serde(default)]
    pub auto_close: bool,
    /// Cumulative tokens — what actually counts against a Max subscription.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<TokenUsage>,
    /// User-editable label shown in the viewer sidebar (Lot 1a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub unread: bool,
    /// Git HEAD of the session cwd at start; the base `GET /api/sessions/:id/changes` diffs against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_sha: Option<String>,
    /// Gateway session id whose vault-run artefacts were folded into this
    /// session's prompt (Lot 6a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_from: Option<String>,
    /// Depth of this session in a `contextFrom` chain. `None` for an
    /// unchained launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_depth: Option<u32>,
    /// Where the session runs: the project checkout or a ticket worktree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Workspace>,
    /// Non-fatal notes about how the launch was resolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// The session was launched headless; a resume of it stays headless.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub headless: bool,
    /// Context fill of the latest assistant message, plus compactions seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextUsage>,
    /// The agent's own task list, bounded to the last `MAX_AGENT_TASKS` items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<AgentTask>,
}

impl SessionRecord {
    /// The provider's own session id, from the neutral key or an old row's legacy key.
    pub fn session_id_for_resume(&self) -> Option<String> {
        self.provider_session_id
            .clone()
            .or_else(|| self.claude_session_id.clone())
    }

    /// Rewrites `cwd` and the workspace path in their plain form, never `\\?\...`.
    pub fn use_plain_paths(&mut self) {
        self.cwd = aidp_state::plain_path_str(&self.cwd);
        if let Some(workspace) = self.workspace.as_mut() {
            workspace.path = aidp_state::plain_path(&workspace.path);
        }
    }

    /// True for an interactive prompt session of the viewer that no run, flow, automation or one-shot owns.
    pub fn is_free_standing(&self) -> bool {
        self.kind().is_some()
            && self.automation_id.is_none()
            && self.automation_run_id.is_none()
            && self.workflow_run_id.is_none()
            && !self.auto_close
            && !self.headless
    }

    /// True when the session has a budget cap and has spent all of it.
    pub fn budget_spent(&self) -> bool {
        self.max_budget_usd
            .is_some_and(|max| self.cost_usd.unwrap_or(0.0) >= max)
    }

    /// True when a restart requeued a session that already ran: only then does a queued record carry real work.
    pub fn has_run(&self) -> bool {
        self.resumed
    }

    /// `Free` for a prompt session started from the viewer, `None` otherwise.
    pub fn kind(&self) -> Option<SessionKind> {
        (self.engine == ENGINE_PROMPT && self.origin.is(OriginKind::Ui))
            .then_some(SessionKind::Free)
    }
}

/// A worktree launch refused before any session was created.
#[derive(Debug, thiserror::Error)]
#[error("{detail}")]
pub struct WorktreeRefused {
    /// Stable machine-read value, the slug of the underlying worktree error.
    pub slug: &'static str,
    pub detail: String,
}

impl aidp_core::models::enums::HasErrorKind for WorktreeRefused {
    fn kind(&self) -> aidp_core::models::enums::ErrorKind {
        aidp_core::models::enums::ErrorKind::Conflict
    }
}

/// Gate names an HTTP caller of `POST /api/sessions` may self-approve via `auto_approve_gates`.
/// Enforced in `http.rs` only; trusted in-process callers may pass the `*` wildcard.
pub const SELF_APPROVABLE_GATES_FROM_HTTP: &[&str] = &["pr"];

#[derive(Serialize, Deserialize, Debug, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    pub project_id: String,
    /// v7 | v4 | prompt (default: v7 when a template is given, else prompt)
    pub engine: Option<String>,
    pub template_id: Option<String>,
    pub target: Option<String>,
    pub inputs: Option<BTreeMap<String, String>>,
    /// Raw prompt (engine `prompt`), or extra instructions appended for v7/v4.
    pub prompt: Option<String>,
    pub permission_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strict_mcp_config: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_config_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp_servers: Option<Vec<Value>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub denied_shell_commands: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub denied_mcp_tools: BTreeMap<String, Vec<String>>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Agent provider id overriding every other provider choice for this launch.
    #[serde(default)]
    pub provider: Option<String>,
    /// Role the routing matrix sees when `provider` is `auto`; set by the gateway, dropped from a client body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_role: Option<String>,
    /// Stage the routing matrix sees when `provider` is `auto`; set by the gateway, dropped from a client body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_stage: Option<String>,
    pub max_budget_usd: Option<f64>,
    pub origin: Option<Origin>,
    pub automation_id: Option<String>,
    pub automation_run_id: Option<String>,
    /// Gateway session id to resume (resumes the agent session stored on it).
    pub resume_from: Option<String>,
    /// End the process after the first completed turn with no pending question. Default: origin != "ui".
    pub auto_close: Option<bool>,
    /// Dispatch priority of a queued launch (descending, ties broken by queuedAt).
    pub priority: Option<i32>,
    /// Gateway session id whose vault-run artefacts are folded into this session's prompt (Lot 6a).
    pub context_from: Option<String>,
    /// Gates an autonomous session may answer itself; exported as `AIDP_AUTO_APPROVE_GATES`.
    pub auto_approve_gates: Option<Vec<String>>,
    /// Path to a JSON inputs file, handed to the driver as `--inputs-file`.
    pub inputs_file: Option<String>,
    /// Ticket key whose worktree the session runs in. Ignored for `ui` launches.
    #[serde(default)]
    pub worktree: Option<String>,
    /// Where the session runs; defaults to the project checkout.
    #[serde(default)]
    pub workspace: Option<WorkspaceRequest>,
    /// Label of the session; defaults to the first line of the prompt.
    #[serde(default)]
    pub title: Option<String>,
    /// When true, `resume_from` is a Claude Code transcript id rather than a gateway session id.
    #[serde(default)]
    pub external: Option<bool>,
    /// Extra environment variables exported to the session's agent process.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// Writers sharing this non-empty group may run together in one workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_writer_group: Option<String>,
    /// Extra `--allowedTools` rules appended to the launch tail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_tools: Vec<String>,
    /// Project key the session's `rag` MCP server searches; when set the session gets that server and tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rag_project: Option<String>,
    /// Extra directories the session may read and write, appended as `--add-dir` to the launch tail.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add_dirs: Vec<PathBuf>,
    /// Never relay a permission prompt: `default` becomes `dontAsk`, unallowed calls are denied.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub headless: bool,
    /// Who launches the agent sessions of a native run. Set in process by a flow launch, never read from a request body.
    #[serde(skip)]
    pub agent_executor: crate::models::enums::AgentExecutor,
}

impl StartRequest {
    /// A launch body from a client: the routing role and stage belong to the gateway and are dropped.
    pub fn from_public_body(body: Value) -> serde_json::Result<Self> {
        let mut request: Self = serde_json::from_value(body)?;
        request.route_role = None;
        request.route_stage = None;
        Ok(request)
    }
}

/// Runs once, after the session `rec` ended and its `session.ended` event was published.
pub type SessionEndHook = Box<dyn FnOnce(&SessionRecord) + Send>;

struct Live {
    /// `None` once the event thread saw the agent exit; cancel is then a no-op.
    handle: Mutex<Option<Arc<dyn AgentControl>>>,
    events: Mutex<crate::models::EventWindow>,
    log: Mutex<crate::models::event_log::EventLog>,
    last_turn_error: AtomicBool,
    /// The text the last turn failed with, kept only while that turn is the last one; never assistant text.
    provider_error: Mutex<Option<String>>,
    /// Workflow run ids already tailed, so a resume never spawns a second watcher.
    workflow_runs: Mutex<HashSet<String>>,
    /// Set at session end to retire every watcher thread of this session.
    workflow_stop: Arc<AtomicBool>,
    permission_requests: Mutex<
        std::collections::VecDeque<
            crate::models::hosted_permission_request::HostedPermissionRequest,
        >,
    >,
}

pub struct SessionManager {
    dir: PathBuf,
    /// The gateway state dir — the PARENT of `dir` (the `state_dir` argument
    /// of `load`). Where the rate-limit history and the queue file live.
    state_dir: PathBuf,
    /// The records that are not final (queued or running) plus none of the past ones: the
    /// rest live in the `sessions` table.
    index: Mutex<HashMap<String, SessionRecord>>,
    database: Arc<aidp_state::StateDb>,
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
use session_workspace::{project_workspace, ResolvedWorkspace};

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
    validate_permission_mode, ChainDecision, EFFORTS, MAX_CHAIN_DEPTH, PERMISSION_MODES,
};

#[path = "session_launch.rs"]
mod session_launch;

#[path = "session_query.rs"]
mod session_query;
#[cfg(test)]
use session_query::matches_q;
pub use session_query::render_markdown;
#[path = "session_agent_events.rs"]
mod session_agent_events;
use session_agent_events::{agent_answers, session_error};

use session_query::tail;

/// The outcome of a launch attempt: either it started immediately, or the
/// project was already busy and it was parked in the queue.
pub enum Launch {
    Started(Box<SessionRecord>),
    Queued(Box<QueuedLaunch>),
}

impl Launch {
    pub fn id(&self) -> &str {
        match self {
            Launch::Started(rec) => &rec.id,
            Launch::Queued(q) => &q.id,
        }
    }

    pub fn status(&self) -> &str {
        match self {
            Launch::Started(rec) => rec.status.as_str(),
            Launch::Queued(q) => &q.status,
        }
    }

    pub fn record(&self) -> Option<&SessionRecord> {
        match self {
            Launch::Started(rec) => Some(rec.as_ref()),
            Launch::Queued(_) => None,
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Launch::Started(rec) => json!(rec),
            Launch::Queued(q) => q.public(),
        }
    }
}

/// Error message `start()` refuses a new launch with once `shutdown()` has
/// begun; `http.rs` maps it to `503`.
pub const SHUTTING_DOWN_ERROR: &str = "gateway is shutting down";

/// The state database of `state_dir`; an error naming the file when it cannot be opened.
fn open_database(state_dir: &Path) -> anyhow::Result<Arc<aidp_state::StateDb>> {
    let file = aidp_state::db_path(state_dir);
    aidp_state::StateDb::shared(&file).with_context(|| {
        format!(
            "the state database {} cannot be opened: sessions would not persist",
            file.display()
        )
    })
}

impl SessionManager {
    /// Load with the production process runner, which spawns the real
    /// agent CLI. Fails when the state database cannot be opened.
    pub fn try_load(
        state_dir: &Path,
        bus: Arc<Bus>,
        projects: Arc<Projects>,
    ) -> anyhow::Result<Arc<Self>> {
        let (config, refused) = load_providers_config();
        let manager = Self::try_load_with_runner(
            state_dir,
            bus,
            projects,
            crate::builtin_providers::production_runner(),
        )?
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
        let usable: HashSet<String> = crate::session_db::queued_launches(&database)
            .into_iter()
            .map(|entry| entry.id)
            .collect();
        let mut index = HashMap::new();
        for mut rec in crate::session_db::open_records(&database).unwrap_or_default() {
            if rec.status == SessionStatus::Queued && !usable.contains(&rec.id) {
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
            index.insert(rec.id.clone(), rec);
        }
        match crate::session_db::delete_orphan_queue_rows(&database) {
            Ok(0) => {}
            Ok(count) => warn!("{count} queue row(s) without a session deleted at boot"),
            Err(error) => warn!("orphan queue rows not deleted: {error:#}"),
        }
        for id in crate::session_db::queue_row_ids(&database) {
            if !usable.contains(&id) {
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
        });
        Ok(manager)
    }

    /// Drops the prompt, inputs, journal and event file of unpinned sessions that ended over `gateway.detail_retention_days` ago (`0`: none); the summary row stays. Bounded to `SESSION_PURGE_BATCH` per call, returns how many.
    pub fn purge_old_details(&self) -> usize {
        let Some(cutoff) = crate::retention::detail_cutoff() else {
            return 0;
        };
        let cutoff = cutoff.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        match crate::session_db::purge_details(&self.database, &cutoff, SESSION_PURGE_BATCH) {
            Ok(ids) => {
                for id in &ids {
                    crate::purge_paths::remove_file(&self.events_file(id), id, EVENTS_FILE_SUFFIX);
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
        let cutoff = crate::retention::detail_cutoff()
            .map(|cutoff| cutoff.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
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
#[path = "../tests/unit/session_agent_contract_tests.rs"]
mod session_agent_contract_tests;

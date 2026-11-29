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

/// First prompt line cut to [`AUTO_TITLE_MAX_CHARS`] characters, or `None` for a blank prompt.
fn auto_title(prompt: Option<&str>) -> Option<String> {
    let line = prompt?
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())?;
    Some(line.chars().take(AUTO_TITLE_MAX_CHARS).collect())
}

/// The title given on the request, else the one derived from its prompt.
fn resolve_title(req: &StartRequest) -> Option<String> {
    req.title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string)
        .or_else(|| auto_title(req.prompt.as_deref()))
}

/// Attachments of a reply body; empty when the field is missing.
fn parse_attachments(body: &Value) -> anyhow::Result<Vec<crate::models::Attachment>> {
    let values: Vec<Value> = match body.get(ATTACHMENTS_FIELD) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(values)) => values.clone(),
        Some(_) => bail!("invalid {ATTACHMENTS_FIELD}: expected an array"),
    };
    crate::attachments::parse_attachments(&values)
        .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))
}

/// The typed session error a provider failure maps to, so HTTP handlers keep their status codes.
/// The answers of the reply to `questions`, in question order; a question can be keyed by its text or its index.
fn agent_answers(questions: &Value, replies: &Value) -> Vec<AgentAnswer> {
    let empty = Vec::new();
    questions
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .enumerate()
        .filter_map(|(index, question)| {
            let text = question["question"].as_str().unwrap_or("");
            let reply = replies
                .get(text)
                .or_else(|| replies.get(index.to_string()))?;
            let labels = match &reply["answer"] {
                Value::Array(labels) => labels
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
                other => vec![other.as_str().unwrap_or_default().to_string()],
            };
            Some(AgentAnswer {
                index,
                question: text.to_string(),
                labels,
                note: reply["note"].as_str().map(str::to_string),
            })
        })
        .collect()
}

fn session_error(error: AgentError) -> anyhow::Error {
    match error {
        AgentError::NotFound(message) => {
            crate::session_error::SessionError::NotFound(message).into()
        }
        AgentError::Config(message) => crate::session_error::SessionError::Config(message).into(),
        other => other.into(),
    }
}

/// Where a launch runs and what to report about that choice.
struct ResolvedWorkspace {
    workspace: Workspace,
    warnings: Vec<String>,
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

/// The user's providers config, or the default one and the reason when the file is unreadable.
fn load_providers_config() -> (ProvidersConfig, Option<String>) {
    let Some(home) = aidp_core::vault::home_dir() else {
        return (ProvidersConfig::default(), None);
    };
    match ProvidersConfig::load(&home) {
        Ok(config) => (config, None),
        Err(error) => {
            tracing::error!("providers and routing of config.json refused, auto and alias launches are refused until it is fixed: {error}");
            (ProvidersConfig::default(), Some(error.to_string()))
        }
    }
}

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

/// The checkout of a project, as a workspace.
fn project_workspace(path: &str) -> Workspace {
    Workspace {
        kind: WorkspaceKind::Project,
        path: PathBuf::from(path),
        branch: None,
        name: None,
    }
}

/// The test checkout a flow pipeline step works in: a step of a `workspace: project` flow (origin
/// `flow`, no ticket worktree, no explicit workspace) of a project that has one.
fn flow_test_checkout(
    req: &StartRequest,
    origin: &Origin,
    project: &crate::projects::Project,
) -> Option<String> {
    (origin.is(OriginKind::Flow) && req.worktree.is_none() && req.workspace.is_none())
        .then(|| project.test_checkout.clone())
        .flatten()
}

/// The admission key of a record: its workspace, else the checkout at its cwd.
pub(crate) fn workspace_key_of(record: &SessionRecord) -> String {
    match &record.workspace {
        Some(workspace) => workspace.key(),
        None => project_workspace(&record.cwd).key(),
    }
}

/// True when the queued launch asks for the read-only `plan` permission mode.
fn queued_read_only(entry: &QueuedLaunch) -> bool {
    serde_json::from_value::<StartRequest>(entry.request.clone())
        .map(|req| {
            req.permission_mode
                .as_deref()
                .is_some_and(|mode| PermissionMode::Plan.is_named(mode))
        })
        .unwrap_or(false)
}

/// The shared-writer group the queued launch asked for, if any.
fn queued_writer_group(entry: &QueuedLaunch) -> Option<String> {
    serde_json::from_value::<StartRequest>(entry.request.clone())
        .ok()
        .and_then(|req| req.shared_writer_group)
}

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

fn tail(s: &str, n: usize) -> String {
    match n
        .checked_sub(1)
        .and_then(|skip| s.char_indices().rev().nth(skip))
    {
        Some((start, _)) => s[start..].to_string(),
        None if n == 0 => String::new(),
        None => s.to_string(),
    }
}

/// Case-insensitive `GET /api/sessions?q=` match on title, template, target and project name.
/// A blank needle matches everything.
fn matches_q(rec: &SessionRecord, needle: &str) -> bool {
    let n = needle.trim().to_lowercase();
    if n.is_empty() {
        return true;
    }
    [
        rec.title.as_deref(),
        rec.template_id.as_deref(),
        rec.target.as_deref(),
        Some(rec.project_name.as_str()),
    ]
    .into_iter()
    .flatten()
    .any(|f| f.to_lowercase().contains(&n))
}

/// Render a session transcript as standalone Markdown: title, metadata, one section per event.
/// Never panics on a missing key.
pub fn render_markdown(rec: &SessionRecord, events: &[Value]) -> String {
    let mut out = String::new();
    let heading = rec
        .title
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("Session {}", rec.id));
    out.push_str(&format!("# {heading}\n\n"));

    out.push_str("## Metadata\n\n");
    out.push_str(&format!("- **Project**: {}\n", rec.project_name));
    out.push_str(&format!("- **Engine**: {}\n", rec.engine));
    if let Some(t) = &rec.template_id {
        out.push_str(&format!("- **Template**: {t}\n"));
    }
    if let Some(t) = &rec.target {
        out.push_str(&format!("- **Target**: {t}\n"));
    }
    out.push_str(&format!("- **Status**: {}\n", rec.status.as_str()));
    out.push_str(&format!("- **Started**: {}\n", rec.started_at));
    if let Some(e) = &rec.ended_at {
        out.push_str(&format!("- **Ended**: {e}\n"));
    }
    out.push_str(&format!("- **Turns**: {}\n\n", rec.turns));

    out.push_str("## Transcript\n\n");
    for ev in events {
        let kind = ev.get("kind").and_then(Value::as_str).unwrap_or("");
        let parsed_kind = ev
            .get("kind")
            .cloned()
            .and_then(|k| serde_json::from_value::<SessionEventKind>(k).ok());
        match parsed_kind {
            Some(SessionEventKind::Text) => {
                let text = ev.get("text").and_then(Value::as_str).unwrap_or_default();
                out.push_str(text);
                out.push_str("\n\n");
            }
            Some(SessionEventKind::Thinking) => {
                let text = ev.get("text").and_then(Value::as_str).unwrap_or_default();
                out.push_str("*Thinking:* ");
                out.push_str(text);
                out.push_str("\n\n");
            }
            Some(SessionEventKind::UserMessage) => {
                let text = ev.get("text").and_then(Value::as_str).unwrap_or_default();
                out.push_str("**User:** ");
                out.push_str(text);
                out.push_str("\n\n");
            }
            Some(SessionEventKind::ToolUse) => {
                let name = ev
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(DEFAULT_TOOL_NAME);
                let input = ev.get("input").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**Tool call: {name}**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&input).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::ToolResult) => {
                let content = ev
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let is_error = ev.get("isError").and_then(Value::as_bool).unwrap_or(false);
                let label = if is_error {
                    "Tool result (error)"
                } else {
                    "Tool result"
                };
                out.push_str(&format!("**{label}:**\n\n```\n{content}\n```\n\n"));
            }
            Some(SessionEventKind::Raw) => {
                let raw = ev.get("raw").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**Raw event:**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&raw).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::System) => {
                let subtype = ev
                    .get("subtype")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                out.push_str(&format!(
                    "**System ({subtype}):**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(ev).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::TurnEnd) => {
                let result = ev.get("result").and_then(Value::as_str).unwrap_or_default();
                out.push_str("**Turn end:** ");
                out.push_str(if result.is_empty() {
                    NO_RESULT_TEXT
                } else {
                    result
                });
                out.push_str("\n\n");
            }
            Some(SessionEventKind::WorkflowProgress) => {
                let run_id = ev.get("runId").and_then(Value::as_str).unwrap_or("");
                let agent = ev.get("agent").and_then(Value::as_str).unwrap_or("");
                let status = ev.get("status").and_then(Value::as_str).unwrap_or("");
                let phase = ev.get("phase").and_then(Value::as_str).unwrap_or("");
                out.push_str(&format!(
                    "**Workflow progress ({run_id}):** {agent} [{phase}] — {status}\n\n"
                ));
            }
            Some(SessionEventKind::Question) => {
                let questions = ev.get("questions").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**Question:**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&questions).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::UserReply) => {
                let answers = ev.get("answers").cloned().unwrap_or(Value::Null);
                out.push_str(&format!(
                    "**User reply:**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(&answers).unwrap_or_default()
                ));
            }
            Some(SessionEventKind::Log) => {
                let text = ev.get("text").and_then(Value::as_str).unwrap_or_default();
                out.push_str(&format!("```\n{text}\n```\n\n"));
            }
            Some(SessionEventKind::Error) => {
                let message = ev
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                out.push_str(&format!("**Error:** {message}\n\n"));
            }
            None => {
                out.push_str(&format!(
                    "**Unknown event ({kind}):**\n\n```json\n{}\n```\n\n",
                    serde_json::to_string_pretty(ev).unwrap_or_default()
                ));
            }
        }
    }
    out
}

/// Hard cap on `contextFrom` chain depth, overridable via
/// `AIDP_MAX_CHAIN_DEPTH` (mirrors `AIDP_MAX_UTILIZATION` in automations.rs).
pub const MAX_CHAIN_DEPTH: u32 = 3;

/// Error message `start()` refuses a new launch with once `shutdown()` has
/// begun; `http.rs` maps it to `503`.
pub const SHUTTING_DOWN_ERROR: &str = "gateway is shutting down";

/// Parse the raw `AIDP_MAX_CHAIN_DEPTH`, falling back to [`MAX_CHAIN_DEPTH`] when unset or invalid.
/// Deterministic seam for tests.
fn resolve_cap(raw: Option<String>) -> u32 {
    raw.and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(MAX_CHAIN_DEPTH)
}

/// Effective chain-depth cap: `AIDP_MAX_CHAIN_DEPTH` when parsable, else [`MAX_CHAIN_DEPTH`].
/// Every chain bound must read this, never the bare constant.
pub fn max_chain_depth() -> u32 {
    resolve_cap(std::env::var(MAX_CHAIN_DEPTH_ENV).ok())
}

/// The outcome of admitting (or refusing) a chained launch.
#[derive(Debug, PartialEq)]
pub enum ChainDecision {
    Admit { depth: u32 },
    Cycle(String),
    TooDeep { depth: u32, max: u32 },
}

/// Decide whether a chained launch may proceed; `ancestry` is the parent chain, parent first.
/// Refuses a cycle or a depth over the cap; callers `bail!`.
pub fn decide_chain(child_id: &str, ancestry: &[String], parent_depth: u32) -> ChainDecision {
    if ancestry.iter().any(|id| id == child_id) {
        return ChainDecision::Cycle(child_id.to_string());
    }
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for id in ancestry {
        if !seen.insert(id.as_str()) {
            return ChainDecision::Cycle(id.clone());
        }
    }
    let depth = parent_depth + 1;
    let max = max_chain_depth();
    if depth > max {
        return ChainDecision::TooDeep { depth, max };
    }
    ChainDecision::Admit { depth }
}

/// `requested` wins when `Some`, else the parent's budget cap is inherited.
/// The cap is inherited, not decremented: `cost_usd` is only an estimate.
pub fn inherit_budget(parent: Option<f64>, requested: Option<f64>) -> Option<f64> {
    requested.or(parent)
}

fn build_prompt(req: &StartRequest, engine: &str, generation: &str) -> String {
    if engine == ENGINE_PROMPT {
        return req.prompt.clone().unwrap_or_default().trim().to_string();
    }
    let inputs: BTreeMap<String, String> = req
        .inputs
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .collect();
    let extra = req
        .prompt
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| format!("\n\n{p}"))
        .unwrap_or_default();
    let template = req.template_id.clone().unwrap_or_default();

    if engine == ENGINE_V4 {
        let kv = inputs
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ");
        let kv = if kv.is_empty() {
            String::new()
        } else {
            format!(" {kv}")
        };
        return format!("run pipeline v4 template={template}{kv}{extra}");
    }

    let mut p = format!("/run-pipeline-{generation} {template}");
    if let Some(t) = req
        .target
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        p.push(' ');
        p.push_str(t);
    }
    if !inputs.is_empty() {
        p.push_str(&format!(
            "\n\nPipeline inputs, already decided (pass them as --inputs JSON, do not ask again): {}",
            serde_json::to_string(&inputs).unwrap_or_default()
        ));
    }
    if let Some(path) = req
        .inputs_file
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        p.push_str(&format!(
            "\n\nPipeline inputs, already decided, are in {path} (ASCII-escaped JSON): pass `--inputs-file {path}` to `aidp run start`, do not ask for them again."
        ));
    }
    p.push_str(
        "\nThe template and target above are final: do not ask which template or target to use.",
    );
    p + &extra
}

/// The requested mode, else `default`; a headless launch runs `dontAsk` instead of `default`.
fn launch_permission_mode(
    requested: Option<&str>,
    headless: bool,
) -> anyhow::Result<PermissionMode> {
    let requested = match requested.filter(|mode| !mode.is_empty()) {
        Some(mode) => {
            Some(PermissionMode::parse(mode).ok_or_else(|| invalid_permission_mode(mode))?)
        }
        None => None,
    };
    Ok(if headless {
        PermissionMode::headless(requested)
    } else {
        requested.unwrap_or_default()
    })
}

/// Permission modes a launch may request.
pub const PERMISSION_MODES: &[&str] = &[
    PermissionMode::Default.as_wire_str(),
    PermissionMode::AcceptEdits.as_wire_str(),
    PermissionMode::Bypass.as_wire_str(),
    PermissionMode::Plan.as_wire_str(),
    PermissionMode::Auto.as_wire_str(),
    PermissionMode::DontAsk.as_wire_str(),
];

/// Effort levels a launch may request.
pub const EFFORTS: &[&str] = &[
    EFFORT_LOW,
    EFFORT_MEDIUM,
    EFFORT_HIGH,
    EFFORT_XHIGH,
    EFFORT_MAX,
];

/// Reject a `permissionMode` outside [`PERMISSION_MODES`].
pub fn validate_permission_mode(v: &str) -> anyhow::Result<()> {
    match PermissionMode::parse(v) {
        Some(_) => Ok(()),
        None => Err(invalid_permission_mode(v)),
    }
}

fn invalid_permission_mode(v: &str) -> anyhow::Error {
    anyhow!(
        "permissionMode must be one of: {} (got {:?})",
        PERMISSION_MODES.join(", "),
        v
    )
}

/// Reject an `effort` outside [`EFFORTS`].
pub fn validate_effort(v: &str) -> anyhow::Result<()> {
    if EFFORTS.contains(&v) {
        return Ok(());
    }
    bail!(
        "effort must be one of: {} (got {:?})",
        EFFORTS.join(", "),
        v
    )
}

/// A character allow-list rather than an enum, so new model ids keep working.
pub fn validate_model(v: &str) -> anyhow::Result<()> {
    if is_safe_identifier(v) {
        return Ok(());
    }
    bail!("model may only contain letters, digits, '.', '_' and '-' (max 64 chars); got {v:?}")
}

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

/// Turns each entry of a legacy `queue.json` into a queued session with its replay row, then renames
/// the file `queue.json.imported`. An unreadable file is left in place and reported by
/// `unreadable_documents`.
fn import_queue_file(database: &aidp_state::StateDb, state_dir: &Path, projects: &Projects) {
    let file = state_dir.join(crate::queue::QUEUE_FILE);
    let entries = match crate::store::read_json_checked::<Vec<QueuedLaunch>>(&file) {
        Ok(Some(entries)) => entries,
        Ok(None) => return,
        Err(error) => {
            warn!("{} is left untouched: {error}", file.display());
            return;
        }
    };
    for entry in &entries {
        if crate::session_db::exists(database, &entry.id) {
            warn!(
                "queued launch {} not imported: a session has that id",
                entry.id
            );
            continue;
        }
        let mut entry = entry.clone();
        if crate::session_db::queued_at_millis(&entry.queued_at).is_none() {
            entry.queued_at = now_iso();
        }
        let entry = &entry;
        let request: StartRequest =
            serde_json::from_value(entry.request.clone()).unwrap_or_default();
        let cwd = projects
            .get(&entry.project_id)
            .map(|project| project.path)
            .unwrap_or_default();
        let record = serde_json::from_value::<SessionRecord>(json!({
            "id": entry.id,
            "projectId": entry.project_id,
            "projectName": entry.project_name,
            "cwd": cwd,
            "engine": entry.engine,
            "templateId": entry.template_id,
            "target": entry.target,
            "prompt": request.prompt.clone().unwrap_or_default(),
            "permissionMode": request.permission_mode.clone().unwrap_or_default(),
            "status": SessionStatus::Queued,
            "startedAt": entry.queued_at,
            "origin": entry.origin,
            "title": resolve_title(&request),
        }));
        let saved = record
            .map_err(anyhow::Error::from)
            .and_then(|record| crate::session_db::save_queued(database, &record, entry));
        if let Err(error) = saved {
            warn!("queued launch {} not imported: {error:#}", entry.id);
        }
    }
    let imported = file.with_file_name(format!(
        "{}{QUEUE_IMPORTED_SUFFIX}",
        crate::queue::QUEUE_FILE
    ));
    if let Err(error) = std::fs::rename(&file, &imported) {
        warn!("{} not renamed after its import: {error}", file.display());
    }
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

    /// Gives child agents this instance's environment, overriding conflicting launch values.
    pub fn with_runtime_environment(
        self: Arc<Self>,
        environment: BTreeMap<String, String>,
    ) -> Arc<Self> {
        *lock(&self.runtime_environment) = Some(environment);
        self
    }

    /// Ephemeral MCP definitions shared by every launch path of this runtime.
    pub fn mcp_configurations(
        &self,
    ) -> &Arc<crate::models::mcp_configuration_registry::McpConfigurationRegistry> {
        &self.mcp_configurations
    }

    pub(crate) fn runtime_environment(&self) -> BTreeMap<String, String> {
        lock(&self.runtime_environment).clone().unwrap_or_default()
    }

    pub(crate) fn configured_skill_root(&self) -> Option<PathBuf> {
        lock(&self.runtime_environment)
            .as_ref()
            .and_then(|environment| environment.get(SKILL_ROOT_ENV).map(PathBuf::from))
            .or_else(skill_root)
    }

    fn configured_vault(&self) -> anyhow::Result<Option<aidp_core::vault::Vault>> {
        let environment = lock(&self.runtime_environment);
        let Some(environment) = environment.as_ref() else {
            return Ok(aidp_core::vault::resolve_global());
        };
        let Some(value) = environment.get(crate::models::constants::flow_execution::VAULT_ENV)
        else {
            return Ok(None);
        };
        if aidp_core::vault::is_disabled(value) || value.trim().is_empty() {
            return Ok(None);
        }
        let root = Path::new(value);
        if !root.is_absolute() {
            bail!(crate::models::constants::launch_policy::INVALID_SCOPED_VAULT);
        }
        Ok(aidp_core::vault::resolve(Some(root), root))
    }

    /// Registers `provider` under `id`, replacing any provider already there.
    pub fn with_provider(self: Arc<Self>, id: &str, provider: Arc<dyn AgentProvider>) -> Arc<Self> {
        lock(&self.providers).insert(id.to_string(), provider);
        self
    }

    /// Sets the provider defaults and the tier-to-model mapping used at launch.
    pub fn with_providers_config(self: Arc<Self>, config: ProvidersConfig) -> Arc<Self> {
        self.set_providers_config(config);
        self
    }

    /// Swaps in `config` and the providers it declares, atomically for every launch. Live
    /// sessions keep the provider they started with; a provider the config no longer declares
    /// leaves the registry and loses its cooldown and rate-limit snapshot.
    pub fn set_providers_config(&self, config: ProvidersConfig) {
        *lock(&self.providers_error) = None;
        let rebuilt = crate::builtin_providers::builtin_providers(self.runner.clone(), &config);
        let mut current = lock(&self.providers_config);
        let mut providers = lock(&self.providers);
        let before: Vec<String> = providers.keys().cloned().collect();
        for id in current.entries.keys().chain(config.entries.keys()) {
            if current.runner_of(id).is_some() || config.runner_of(id).is_some() {
                providers.remove(id);
            }
        }
        providers.extend(
            rebuilt.into_iter().filter(|(id, _)| {
                config.entries.contains_key(id) || current.entries.contains_key(id)
            }),
        );
        *current = config;
        let removed: Vec<String> = before
            .into_iter()
            .filter(|id| !providers.contains_key(id))
            .collect();
        self.forget_routing_of(&removed);
    }

    /// The providers config launches resolve against now.
    pub fn providers_config(&self) -> ProvidersConfig {
        lock(&self.providers_config).clone()
    }

    /// Refuses a launch `env` that sets a variable any provider reserves for its own entry.
    fn refuse_reserved_env(&self, env: &BTreeMap<String, String>) -> anyhow::Result<()> {
        let providers = self.providers();
        match env
            .keys()
            .find(|name| providers.iter().any(|provider| provider.reserved_env(name)))
        {
            Some(name) => bail!(
                "{}: {name}",
                crate::models::constants::launch_policy::RESERVED_ENV_REFUSAL
            ),
            None => Ok(()),
        }
    }

    /// Drops from `env` the variables only another registered provider reserves and returns the
    /// daemon's inherited ones among them, which `provider`'s child must not see either.
    fn strip_foreign_env(
        &self,
        provider: &Arc<dyn AgentProvider>,
        env: &mut Vec<(String, String)>,
    ) -> Vec<String> {
        let all = self.providers();
        env.retain(|(name, _)| {
            !crate::builtin_providers::is_foreign_env(&all, provider.as_ref(), name)
        });
        crate::builtin_providers::inherited_foreign_env(&all, provider.as_ref())
    }

    /// Why config.json's providers or routing could not be read, `None` when they were.
    pub fn providers_error(&self) -> Option<String> {
        lock(&self.providers_error).clone()
    }

    /// Every registered provider, by id.
    pub fn providers(&self) -> Vec<Arc<dyn AgentProvider>> {
        lock(&self.providers).values().cloned().collect()
    }

    /// The directories the registered providers keep inside a repository or worktree.
    pub fn workspace_dirs(&self) -> Vec<String> {
        let mut dirs: Vec<String> = Vec::new();
        for dir in self.providers().iter().filter_map(|p| p.workspace_dir()) {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }

    /// Whether the default provider lets an autonomous session push `branch`.
    pub fn validate_push_branch(&self, branch: &str) -> Result<(), String> {
        let provider = self.default_provider().map_err(|error| error.to_string())?;
        provider
            .validate_spec(&AgentSpec {
                autonomous: true,
                allowed_push_branch: Some(branch.to_string()),
                ..AgentSpec::default()
            })
            .map_err(|error| match error {
                AgentError::Config(message) => message,
                other => other.to_string(),
            })
    }

    /// The provider a launch that names none runs on.
    pub fn default_provider(&self) -> anyhow::Result<Arc<dyn AgentProvider>> {
        let route = RouteRequest {
            role: AgentRole::Executor.as_str().to_string(),
            ..RouteRequest::default()
        };
        self.resolve_launch_provider(None, None, &route, None)
            .map(|launch| launch.provider)
    }

    /// The provider, concrete model and, for `auto`, the matrix decision of a launch with model
    /// tier `tier`. The decision is only taken here; the launch logs it once it really starts.
    fn resolve_launch_provider(
        &self,
        tier: Option<&str>,
        provider_override: Option<&str>,
        route: &RouteRequest,
        screen: Option<&AgentSpec>,
    ) -> anyhow::Result<LaunchProvider> {
        if let Some(error) = lock(&self.providers_error).as_deref() {
            if !provider_override.is_some_and(|id| BUILTIN_PROVIDERS.contains(&id)) {
                return Err(AgentError::Config(format!(
                    "{}: {error}",
                    crate::models::constants::launch_policy::PROVIDERS_REFUSED
                ))
                .into());
            }
        }
        let request = ResolveRequest {
            role: route.role.clone(),
            tier: tier.map(str::to_string),
            launch_override: provider_override.map(str::to_string),
            ..ResolveRequest::default()
        };
        let config = lock(&self.providers_config);
        let signals = self.routing_signals();
        let refuses = |id: &str| {
            let spec = screen?;
            let provider = lock(&self.providers).get(id).cloned()?;
            provider.validate_spec(spec).err().map(|error| {
                format!(
                    "{}: {error}",
                    crate::models::constants::launch_policy::ROUTING_REFUSED
                )
            })
        };
        let (resolved, decision) = resolve_screened(&request, route, &config, &signals, &refuses)?;
        let provider = lock(&self.providers)
            .get(&resolved.provider)
            .cloned()
            .ok_or(AgentError::UnknownProvider {
                name: resolved.provider,
                origin: resolved.origin,
            })?;
        Ok(LaunchProvider {
            provider,
            model: resolved.model,
            decision,
        })
    }

    /// Feeds agent events into the session until it exits; returns the exit code and whether it was cancelled.
    fn pump_agent_events(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        events: Receiver<AgentEvent>,
    ) -> (Option<i32>, bool) {
        let mut summary_stale = false;
        let mut after_result = false;
        loop {
            if lock(&live.handle).is_none() {
                return (None, false);
            }
            let received = events.recv_timeout(AGENT_EVENT_WAIT_TIMEOUT);
            let renames_task =
                after_result && matches!(received, Ok(AgentEvent::TasksChanged { .. }));
            after_result = matches!(received, Ok(AgentEvent::ToolResult { .. }));
            let continues_message = !renames_task
                && matches!(
                    received,
                    Ok(AgentEvent::Text { .. }
                        | AgentEvent::Thinking { .. }
                        | AgentEvent::ToolUse { .. }
                        | AgentEvent::Question { .. }
                        | AgentEvent::TasksChanged { .. })
                );
            if summary_stale && !continues_message {
                summary_stale = false;
                self.emit_updated(id);
            }
            match received {
                Ok(AgentEvent::Exited { code, reason }) => {
                    lock(&live.handle).take();
                    return (code, reason == ExitReason::Cancelled);
                }
                Ok(AgentEvent::PermissionRequest {
                    id: request_id,
                    tool,
                    input,
                }) => self.queue_permission_request(id, live, request_id, tool, input),
                Ok(AgentEvent::QuestionRequest {
                    id: request_id,
                    questions,
                }) => self.queue_question_request(id, live, request_id, questions),
                Ok(event) => {
                    summary_stale |= self.apply_agent_event(id, live, event);
                    if summary_stale && renames_task {
                        summary_stale = false;
                        self.emit_updated(id);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    lock(&live.handle).take();
                    return (None, false);
                }
            }
        }
    }

    /// Ends the live agent's input; a provider that cannot is cancelled instead.
    fn close_input(live: &Live) {
        if let Some(handle) = Self::agent(live) {
            if let Err(error) = handle.close_input() {
                warn!("cannot close the agent input, cancelling the agent instead: {error}");
                let _ = handle.cancel();
            }
        }
    }

    /// Stops the live agent and waits for its exit; the reason it reported, `None` when it had already exited.
    fn cancel_agent(live: &Live) -> anyhow::Result<Option<ExitReason>> {
        let Some(handle) = Self::agent(live) else {
            return Ok(None);
        };
        handle.cancel()?;
        Ok(Some(handle.wait()?))
    }

    /// Writes the buffered events of live session `id` to its file, so a reader of the file sees them all.
    fn flush_events(&self, id: &str) {
        let live = lock(&self.live).get(id).cloned();
        if let Some(live) = live {
            lock(&live.log).flush();
        }
    }

    /// Writes and releases the event file handle of live session `id`, before the file is deleted.
    fn close_events(&self, id: &str) {
        let live = lock(&self.live).get(id).cloned();
        if let Some(live) = live {
            lock(&live.log).close();
        }
    }

    fn events_file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}{EVENTS_FILE_SUFFIX}"))
    }

    fn save(&self, rec: &SessionRecord) {
        if let Err(e) = crate::session_db::save(&self.database, rec) {
            error!("cannot save session {}: {e:#}", rec.id);
        }
    }

    fn save_unless_unchanged(&self, rec: &SessionRecord, before: Option<String>) {
        if before.is_none() || serde_json::to_string(rec).ok() != before {
            self.save(rec);
        }
    }

    /// Mutate a record, then persist it unless the closure left it unchanged, all under the index lock so saves keep mutation order.
    fn update<R>(&self, id: &str, f: impl FnOnce(&mut SessionRecord) -> R) -> Option<R> {
        let result = {
            let mut idx = lock(&self.index);
            if let Some(rec) = idx.get_mut(id) {
                let before = serde_json::to_string(rec).ok();
                let result = f(rec);
                self.save_unless_unchanged(rec, before);
                result
            } else {
                let mut rec = crate::session_db::get(&self.database, id)?;
                let before = serde_json::to_string(&rec).ok();
                let result = f(&mut rec);
                self.save_unless_unchanged(&rec, before);
                result
            }
        };
        self.evict_if_idle(id);
        Some(result)
    }

    /// Runs `event` through the session machine, then saves the record and journals the move under the index lock.
    /// `None` when the session does not exist; a rejection, a failed write included, changes nothing.
    fn transition(
        &self,
        id: &str,
        event: SessionEvent,
        extra: impl FnOnce(&mut SessionRecord),
    ) -> Option<Result<Vec<SessionEffect>, SessionReject>> {
        self.apply_transition(id, event, extra, true)
    }

    /// [`Self::transition`] that logs a failed write and still moves the in-memory record.
    fn transition_best_effort(
        &self,
        id: &str,
        event: SessionEvent,
        extra: impl FnOnce(&mut SessionRecord),
    ) -> Option<Result<Vec<SessionEffect>, SessionReject>> {
        self.apply_transition(id, event, extra, false)
    }

    fn apply_transition(
        &self,
        id: &str,
        event: SessionEvent,
        extra: impl FnOnce(&mut SessionRecord),
        require_save: bool,
    ) -> Option<Result<Vec<SessionEffect>, SessionReject>> {
        let outcome = {
            let mut idx = lock(&self.index);
            let cached = idx.contains_key(id);
            let mut rec = match idx.get(id) {
                Some(rec) => rec.clone(),
                None => crate::session_db::get(&self.database, id)?,
            };
            let previous = rec.status;
            let effects = match apply_machine(&mut rec, event) {
                Ok(effects) => effects,
                Err(reject) => return Some(Err(reject)),
            };
            extra(&mut rec);
            let saved = crate::session_db::save_transition(&self.database, &rec, previous, event);
            if let Err(error) = saved {
                error!("cannot save session {}: {error:#}", rec.id);
                if require_save {
                    return Some(Err(SessionReject::NotSaved));
                }
            }
            if cached {
                idx.insert(id.to_string(), rec);
            }
            effects
        };
        self.evict_if_idle(id);
        Some(Ok(outcome))
    }

    /// Stores `question` and moves the session to waiting for the user; `false` when the machine refuses.
    fn ask_question(&self, id: &str, question: PendingQuestion) -> bool {
        let stored = self.transition_best_effort(id, SessionEvent::QuestionAsked, |record| {
            record.pending_question = Some(question)
        });
        matches!(stored, Some(Ok(_)))
    }

    /// Clears the pending question and moves back to running; a refused move still clears the field.
    fn clear_question(&self, id: &str) {
        let clear = |record: &mut SessionRecord| record.pending_question = None;
        if !matches!(
            self.transition_best_effort(id, SessionEvent::QuestionAnswered, clear),
            Some(Ok(_))
        ) {
            self.update(id, clear);
        }
    }

    /// Drops a final record that no live session uses from the in-memory index.
    fn evict_if_idle(&self, id: &str) {
        let mut idx = lock(&self.index);
        let idle = idx
            .get(id)
            .is_some_and(|rec| crate::session_db::is_final(rec.status))
            && !lock(&self.live).contains_key(id);
        if idle {
            idx.remove(id);
        }
    }

    fn snapshot(&self, id: &str) -> Option<SessionRecord> {
        let cached = lock(&self.index).get(id).cloned();
        cached.or_else(|| crate::session_db::get(&self.database, id))
    }

    fn push_event(&self, id: &str, live: &Live, mut ev: Value) {
        ev["ts"] = json!(now_ms());
        lock(&live.events).push(ev.clone());
        let flush_now = ev["kind"].as_str().is_some_and(|kind| {
            [
                SessionEventKind::TurnEnd,
                SessionEventKind::Question,
                SessionEventKind::Error,
            ]
            .iter()
            .any(|flushing| flushing.as_str() == kind)
        });
        lock(&live.log).append(&ev, flush_now);
        if let Some(r) = lock(&self.index).get_mut(id) {
            r.event_count += 1;
        }
    }

    fn summary(rec: &SessionRecord) -> Value {
        let mut summary = json!({
            "sessionId": rec.id,
            "projectId": rec.project_id,
            "projectName": rec.project_name,
            "engine": rec.engine,
            "templateId": rec.template_id,
            "target": rec.target,
            "status": rec.status,
            "origin": rec.origin,
            "automationId": rec.automation_id,
            "automationRunId": rec.automation_run_id,
            "title": rec.title,
            "kind": rec.kind(),
            "pinned": rec.pinned,
            "archived": rec.archived,
            "unread": rec.unread,
            "context": rec.context,
            "tasks": rec.tasks,
        });
        if rec.resumed {
            summary[FIELD_RESUMED] = json!(true);
        }
        summary
    }

    fn emit_updated(&self, id: &str) {
        if let Some(rec) = self.snapshot(id) {
            self.bus.emit(EVENT_UPDATED, Self::summary(&rec));
        }
    }

    pub fn rate_limit(&self) -> Option<RateLimitInfo> {
        lock(&self.rate_limit).clone()
    }

    fn on_rate_limit(&self, next: RateLimitInfo) {
        let changed = {
            let cur = lock(&self.rate_limit);
            match cur.as_ref() {
                None => true,
                Some(c) => {
                    c.status != next.status
                        || c.five_hour.as_ref().map(|w| w.utilization)
                            != next.five_hour.as_ref().map(|w| w.utilization)
                        || c.seven_day.as_ref().map(|w| w.utilization)
                            != next.seven_day.as_ref().map(|w| w.utilization)
                }
            }
        };
        if changed {
            self.bus.emit(
                EVENT_RATE_LIMIT,
                json!({
                    "status": next.status,
                    "fiveHour": next.five_hour.as_ref().map(|w| w.utilization),
                    "sevenDay": next.seven_day.as_ref().map(|w| w.utilization),
                    "isUsingOverage": next.is_using_overage,
                }),
            );
            crate::usage::append_rate_limit(&self.state_dir, &next);
        }
        *lock(&self.rate_limit) = Some(next);
    }

    /// Persisted rate-limit snapshot history, newest first (see `usage.rs`).
    pub fn rate_limit_history(&self, limit: usize) -> Vec<RateLimitInfo> {
        crate::usage::read_rate_limit_history(&self.state_dir, limit)
    }

    /// Tail a launched `Workflow` run's journal on its own thread, publishing bus and JSONL events.
    /// Stops when `live.workflow_stop` is set at session end.
    fn start_workflow_watcher(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        launch: crate::workflow_progress::WorkflowLaunch,
    ) {
        let (mgr, live2, session_id, bus, stop) = (
            self.clone(),
            live.clone(),
            id.to_string(),
            self.bus.clone(),
            live.workflow_stop.clone(),
        );
        crate::workflow_progress::watch(launch, stop, move |mut payload| {
            if let Value::Object(map) = &mut payload {
                map.insert("sessionId".to_string(), json!(session_id));
            }
            mgr.push_event(
                &session_id,
                &live2,
                json!({
                    "kind": SessionEventKind::WorkflowProgress,
                    "runId": payload["runId"],
                    "phase": payload["phase"],
                    "label": payload["label"],
                    "agent": payload["agent"],
                    "status": payload["status"],
                }),
            );
            bus.emit(EVENT_WORKFLOW_PROGRESS, payload);
        });
    }

    /// Store the session's run id from the first `aidp run start` envelope; later ones are ignored.
    /// The capture is logged with the session id and the ticket key of its origin.
    fn capture_run_id(&self, id: &str, run_id: String) {
        let mut ticket_key: Option<String> = None;
        let captured = self
            .update(id, |record| {
                if record.workflow_run_id.is_some() {
                    return false;
                }
                record.workflow_run_id = Some(run_id.clone());
                ticket_key = record.origin.r#ref.clone();
                true
            })
            .unwrap_or(false);
        if captured {
            info!(
                session_id = %id,
                run_id = %run_id,
                ticket_key = ticket_key.as_deref().unwrap_or_default(),
                "session run id captured"
            );
        }
    }

    /// Attaches a question raised as a request to the one already pending, else asks it.
    fn queue_question_request(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        request_id: String,
        questions: Value,
    ) {
        let known = self
            .snapshot(id)
            .is_some_and(|record| record.pending_question.is_some());
        if known {
            self.update(id, |record| {
                if let Some(question) = record.pending_question.as_mut() {
                    question.control_request_id = Some(request_id.clone());
                }
            });
            return;
        }
        let asked = self.ask_question(
            id,
            PendingQuestion {
                tool_use_id: request_id.clone(),
                questions: questions.clone(),
                permission_request_id: None,
                control_request_id: Some(request_id.clone()),
            },
        );
        if !asked {
            return;
        }
        self.push_event(
            id,
            live,
            json!({ "kind": SessionEventKind::Question, "toolUseId": request_id, "questions": questions }),
        );
        if let Some(record) = self.snapshot(id) {
            self.bus.emit(EVENT_QUESTION, Self::summary(&record));
        }
    }

    fn queue_permission_request(
        self: &Arc<Self>,
        id: &str,
        live: &Arc<Live>,
        request_id: String,
        tool: String,
        input: Value,
    ) {
        lock(&live.permission_requests).push_back(
            crate::models::hosted_permission_request::HostedPermissionRequest {
                id: request_id,
                tool,
                input,
            },
        );
        self.show_hosted_permission(id, live);
    }

    /// The name of the provider running session `id`, as its hosted prompts word it.
    fn provider_label(&self, id: &str) -> String {
        let provider_id = self
            .snapshot(id)
            .and_then(|record| record.provider)
            .unwrap_or_else(|| LEGACY_PROVIDER.to_string());
        lock(&self.providers)
            .get(&provider_id)
            .map_or(provider_id, |provider| provider.display_name())
    }

    fn show_hosted_permission(&self, id: &str, live: &Arc<Live>) {
        use crate::models::HostedPermissionWording;
        let wording = HostedPermissionWording::new(self.provider_label(id));
        let mut requests = lock(&live.permission_requests);
        let Some(request) = requests.front().cloned() else {
            return;
        };
        if self
            .snapshot(id)
            .is_some_and(|record| record.pending_question.is_some())
        {
            return;
        }
        let description = format!("{}\n{}", request.tool, request.input);
        let questions =
            serde_json::to_value(vec![crate::models::provider_question::ProviderQuestion {
                question: wording.question(),
                header: wording.header(),
                options: vec![
                    crate::models::provider_question_option::ProviderQuestionOption {
                        label: hosted_permission::DENY.to_string(),
                        description: description.clone(),
                    },
                    crate::models::provider_question_option::ProviderQuestionOption {
                        label: hosted_permission::ALLOW.to_string(),
                        description,
                    },
                ],
            }])
            .unwrap_or(Value::Null);
        let asked = self.ask_question(
            id,
            PendingQuestion {
                tool_use_id: request.id.clone(),
                questions: questions.clone(),
                permission_request_id: Some(request.id.clone()),
                control_request_id: None,
            },
        );
        if !asked {
            let denied =
                Self::agent(live).map(|handle| handle.reply_permission(&request.id, false));
            drop(denied);
            requests.pop_front();
            return;
        }
        self.push_event(id, live, json!({ "kind": SessionEventKind::Question, "toolUseId": request.id, "questions": questions }));
        if let Some(record) = self.snapshot(id) {
            self.bus.emit(EVENT_QUESTION, Self::summary(&record));
        }
    }

    fn system_event(
        subtype: &str,
        provider_session_id: Option<String>,
        model: Option<String>,
        tools: Value,
        permission_mode: Option<String>,
    ) -> Value {
        let mut event = json!({
            "kind": SessionEventKind::System,
            "subtype": subtype,
            "sessionId": provider_session_id,
            "model": model,
            "tools": tools,
        });
        if let Some(mode) = permission_mode {
            event[FIELD_PERMISSION_MODE] = json!(mode);
        }
        event
    }

    /// Applies one event; true when the session summary changed and its update is still to be emitted.
    fn apply_agent_event(self: &Arc<Self>, id: &str, live: &Arc<Live>, event: AgentEvent) -> bool {
        match event {
            AgentEvent::SessionStarted {
                provider_session_id,
                model,
                permission_mode,
                tools,
            } => {
                self.update(id, |r| r.effective_permission_mode = permission_mode.clone());
                if let Some(sid) = &provider_session_id {
                    self.update(id, |r| {
                        r.provider_session_id = Some(sid.clone());
                        r.claude_session_id = Some(sid.clone());
                        if r.model.is_none() {
                            r.model = model.clone();
                        }
                    });
                }
                let event = Self::system_event(
                    INIT_SUBTYPE,
                    provider_session_id,
                    model,
                    tools,
                    permission_mode,
                );
                self.push_event(id, live, event);
            }
            AgentEvent::Notice {
                subtype,
                provider_session_id,
                model,
                permission_mode,
                tools,
            } => {
                let event =
                    Self::system_event(&subtype, provider_session_id, model, tools, permission_mode);
                self.push_event(id, live, event);
            }
            AgentEvent::Compacted => {
                self.update(id, |r| record_compaction(&mut r.context, now_ms()));
                self.emit_updated(id);
            }
            AgentEvent::ContextUsage { tokens, model } => {
                let changed = self
                    .update(id, |r| {
                        let next = context_usage(
                            tokens,
                            model.as_deref().or(r.model.as_deref()),
                            r.context.as_ref(),
                        );
                        let changed = r.context.as_ref() != Some(&next);
                        r.context = Some(next);
                        changed
                    })
                    .unwrap_or(false);
                return changed;
            }
            AgentEvent::TasksChanged { tasks } => {
                self.update(id, |r| r.tasks = tasks);
                return true;
            }
            AgentEvent::Text { text } => {
                if text.is_empty() {
                    return false;
                }
                let t400 = tail(&text, 400);
                if let Some(r) = lock(&self.index).get_mut(id) {
                    r.last_text = Some(t400);
                }
                self.push_event(id, live, json!({ "kind": SessionEventKind::Text, "text": text }));
            }
            AgentEvent::Thinking { text } => {
                self.push_event(id, live, json!({ "kind": SessionEventKind::Thinking, "text": text }));
            }
            AgentEvent::ToolUse {
                id: tool_id,
                name,
                input,
            } => self.push_event(
                id,
                live,
                json!({ "kind": SessionEventKind::ToolUse, "toolUseId": tool_id, "name": name, "input": input }),
            ),
            AgentEvent::Question {
                id: tool_id,
                questions,
            } => {
                let asked = self.ask_question(
                    id,
                    PendingQuestion {
                        tool_use_id: tool_id.clone(),
                        questions: questions.clone(),
                        permission_request_id: None,
                        control_request_id: None,
                    },
                );
                if !asked {
                    return false;
                }
                self.push_event(
                    id,
                    live,
                    json!({ "kind": SessionEventKind::Question, "toolUseId": tool_id, "questions": questions }),
                );
                if let Some(rec) = self.snapshot(id) {
                    let qs: Vec<Value> = questions
                        .as_array()
                        .map(|a| a.iter().map(|q| q["question"].clone()).collect())
                        .unwrap_or_default();
                    let mut d = Self::summary(&rec);
                    d["questions"] = json!(qs);
                    self.bus.emit(EVENT_QUESTION, d);
                }
            }
            AgentEvent::ToolResult {
                id: tool_use_id,
                output,
                is_error,
            } => {
                let content = aidp_agents::output_text(&output);
                self.push_event(
                    id,
                    live,
                    json!({
                        "kind": SessionEventKind::ToolResult,
                        "toolUseId": tool_use_id,
                        "content": content,
                        "isError": is_error,
                    }),
                );
                if let Some(run_id) = crate::workflow_progress::parse_run_start_run_id(&content) {
                    self.capture_run_id(id, run_id);
                }
            }
            AgentEvent::BackgroundRunStarted {
                run_id,
                transcript_dir,
            } => {
                let is_new_run = lock(&live.workflow_runs).insert(run_id.clone());
                if is_new_run {
                    let launch = crate::workflow_progress::WorkflowLaunch {
                        run_id,
                        transcript_dir,
                    };
                    self.start_workflow_watcher(id, live, launch);
                }
            }
            AgentEvent::TurnEnded {
                is_error,
                subtype,
                result,
                cost_usd,
                usage,
                duration_ms,
            } => {
                live.last_turn_error.store(is_error, Ordering::SeqCst);
                *lock(&live.provider_error) = is_error.then(|| {
                    format!("{} {result}", subtype.as_deref().unwrap_or_default())
                });
                let (auto_close, relaunched) = self
                    .update(id, |r| {
                        r.turns += 1;
                        if let Some(c) = cost_usd {
                            r.cost_usd = Some(r.cost_base_usd.unwrap_or(0.0) + c);
                        }
                        if let Some(u) = &usage {
                            let acc = r.usage.get_or_insert_with(TokenUsage::default);
                            acc.input += u.input;
                            acc.output += u.output;
                            acc.cache_read += u.cache_read;
                            acc.cache_create += u.cache_creation;
                        }
                        if !result.is_empty() {
                            r.last_text = Some(tail(&result, 400));
                        } else if is_error {
                            if let Some(s) = &subtype {
                                r.last_text = Some(format!("[{s}]"));
                            }
                        }
                        (r.auto_close && r.pending_question.is_none(), r.resumed)
                    })
                    .unwrap_or_default();
                if relaunched && !is_error {
                    let _ = self.transition_best_effort(id, SessionEvent::TurnCompleted, |_| {});
                }
                self.push_event(
                    id,
                    live,
                    json!({
                        "kind": SessionEventKind::TurnEnd,
                        "result": result,
                        "subtype": subtype,
                        "isError": is_error,
                        "costUsd": cost_usd,
                        "durationMs": duration_ms,
                    }),
                );
                if let Some(rec) = self.snapshot(id) {
                    let mut d = Self::summary(&rec);
                    d["isError"] = json!(is_error);
                    d["costUsd"] = json!(rec.cost_usd);
                    d["usage"] = json!(rec.usage);
                    self.bus.emit(EVENT_TURN_END, d);

                    let (bus, sid, cwd) = (self.bus.clone(), rec.id.clone(), rec.cwd);
                    std::thread::spawn(move || {
                        let count = crate::changes::changed_count(Path::new(&cwd));
                        bus.emit(
                            EVENT_CHANGES,
                            json!({ "sessionId": sid, "fileCount": count }),
                        );
                    });
                }
                if auto_close {
                    Self::close_input(live);
                }
            }
            AgentEvent::RateLimit {
                status,
                is_using_overage,
                five_hour,
                seven_day,
            } => {
                let info = RateLimitInfo {
                    status,
                    is_using_overage,
                    five_hour,
                    seven_day,
                    observed_at: now_ms(),
                };
                if let Some(provider) = self.snapshot(id).and_then(|record| record.provider) {
                    self.note_provider_rate_limit(&provider, &info);
                }
                self.on_rate_limit(info)
            }
            AgentEvent::Log { line } => {
                let event = LogSessionEvent {
                    kind: SessionEventKind::Log,
                    text: line,
                };
                self.push_event(id, live, serde_json::to_value(event).unwrap_or(Value::Null));
            }
            AgentEvent::Raw(raw) => {
                self.push_event(id, live, json!({ "kind": SessionEventKind::Raw, "raw": raw }))
            }
            AgentEvent::PermissionRequest { .. }
            | AgentEvent::QuestionRequest { .. }
            | AgentEvent::Exited { .. } => {}
        }
        false
    }

    /// Every workspace key with a live session; collects live ids first, then locks the index.
    /// This keeps `finish`'s index-then-live lock order.
    fn running_workspace_keys(&self) -> Vec<String> {
        let live_ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        let mut keys: Vec<String> = {
            let idx = lock(&self.index);
            live_ids
                .into_iter()
                .filter_map(|id| idx.get(&id).map(workspace_key_of))
                .collect()
        };
        keys.extend(lock(&self.held_workspaces).keys().cloned());
        keys
    }

    /// True while a session runs in, or a writer holds, the workspace `workspace_key`.
    pub fn is_workspace_busy(&self, workspace_key: &str) -> bool {
        self.running_workspace_keys()
            .iter()
            .any(|key| key == workspace_key)
    }

    /// Reserves a workspace for a writer that is not a session.
    /// Returns false when a session runs there or another writer holds it.
    pub fn try_hold_workspace(&self, workspace_key: &str) -> bool {
        self.hold_workspace_as(workspace_key, None)
    }

    /// Like [`Self::try_hold_workspace`], recording the stage so a conflict can name it.
    pub fn try_hold_workspace_for_stage(&self, workspace_key: &str, stage: &str) -> bool {
        self.hold_workspace_as(workspace_key, Some(stage.to_string()))
    }

    fn hold_workspace_as(&self, workspace_key: &str, stage: Option<String>) -> bool {
        let _gate = lock(&self.admission);
        if self.is_workspace_busy(workspace_key) {
            return false;
        }
        lock(&self.held_workspaces).insert(workspace_key.to_string(), stage);
        true
    }

    /// Frees a workspace taken by [`Self::try_hold_workspace`] and replays a launch queued behind it.
    pub fn release_workspace(self: &Arc<Self>, workspace_key: &str) {
        lock(&self.held_workspaces).remove(workspace_key);
        self.dequeue_next(workspace_key, "");
    }

    /// The provider session id to resume: a gateway session's, or an external one the provider finds.
    fn resume_session_id(
        &self,
        provider: &Arc<dyn AgentProvider>,
        req: &StartRequest,
        project: &crate::projects::Project,
    ) -> anyhow::Result<Option<String>> {
        let external = req.external == Some(true);
        let Some(resume_from) = req.resume_from.as_deref() else {
            if external {
                bail!(MISSING_RESUME_ID_MESSAGE);
            }
            return Ok(None);
        };
        if !provider.capabilities().resume {
            bail!(crate::models::constants::session_resume::RESUME_UNSUPPORTED);
        }
        let session_id = if external {
            provider
                .find_session(&project.path, resume_from)
                .map_err(session_error)?
        } else {
            self.snapshot(resume_from)
                .and_then(|record| record.session_id_for_resume())
                .ok_or_else(|| anyhow!(crate::models::constants::session_resume::RESUME_MISSING))?
        };
        provider
            .validate_session_id(&session_id)
            .map_err(session_error)?;
        Ok(Some(session_id))
    }

    /// Resolves an explicit workspace request; runs before the admission lock.
    /// Allowed roots: every project path and every project test checkout.
    fn resolve_requested_workspace(
        &self,
        requested: &WorkspaceRequest,
        project: &crate::projects::Project,
    ) -> anyhow::Result<ResolvedWorkspace> {
        let project_path = PathBuf::from(&project.path);
        let project_ref = ProjectRef {
            id: project.id.clone(),
            repo: aidp_core::vault::repo_segment(&project_path),
            path: project_path,
        };
        let project_paths: Vec<PathBuf> = self
            .projects
            .list()
            .iter()
            .flat_map(|known| {
                std::iter::once(PathBuf::from(&known.path))
                    .chain(known.test_checkout.as_deref().map(PathBuf::from))
            })
            .collect();
        let vault = self.configured_vault()?;
        let workspace = crate::workspace_resolver::resolve_workspace(
            self.runner.as_ref(),
            requested,
            &project_ref,
            &project_paths,
            vault.as_ref().map(|resolved| resolved.root.as_path()),
        )
        .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))?;
        Ok(ResolvedWorkspace {
            workspace,
            warnings: Vec::new(),
        })
    }

    /// Writer lanes and plan-lane keys of the live sessions; writers include held workspaces.
    fn running_lane_keys(&self) -> (Vec<WriterLane>, Vec<String>) {
        let live_ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        let (mut writers, mut readers) = (Vec::new(), Vec::new());
        {
            let idx = lock(&self.index);
            let groups = lock(&self.session_writer_groups);
            for record in live_ids.iter().filter_map(|id| idx.get(id)) {
                let key = workspace_key_of(record);
                if PermissionMode::Plan.is_named(&record.permission_mode) {
                    readers.push(key);
                } else {
                    writers.push((key, groups.get(&record.id).cloned()));
                }
            }
        }
        writers.extend(
            lock(&self.held_workspaces)
                .keys()
                .map(|key| (key.clone(), None)),
        );
        (writers, readers)
    }

    /// True when the session is no longer live and no other unarchived session shares its workspace.
    fn scratch_is_unused(&self, record: &SessionRecord) -> bool {
        if lock(&self.live).contains_key(&record.id) {
            return false;
        }
        let key = workspace_key_of(record);
        !crate::session_db::workspace_in_use(&self.database, &key, &record.id)
    }

    /// Removes the scratch worktree of an archived session, keeping unsaved work on a ref.
    fn release_scratch_workspace(&self, record: &SessionRecord) {
        let Some(workspace) = record
            .workspace
            .as_ref()
            .filter(|workspace| workspace.kind == WorkspaceKind::Scratch)
        else {
            return;
        };
        let Some(project) = self.projects.get(&record.project_id) else {
            return;
        };
        if let Err(error) = worktrees::release_scratch(
            self.runner.as_ref(),
            &thread::sleep,
            Path::new(&project.path),
            workspace,
            &self.workspace_dirs(),
        ) {
            warn!(session = %record.id, %error, "cannot release scratch workspace");
        }
    }

    /// The directory a native run of `req` works in, prepared like a session's
    /// (ticket worktree, requested workspace); `None` keeps the project checkout.
    pub fn native_workspace(&self, req: &StartRequest) -> anyhow::Result<Option<PathBuf>> {
        let Some(project) = self.projects.get(&req.project_id) else {
            return Ok(None);
        };
        let origin = req
            .origin
            .clone()
            .unwrap_or_else(|| Origin::new(OriginKind::Api.as_str()));
        let resolved = self.resolve_workspace(req, &origin, &project)?;
        let checkout = project_workspace(&project.path).path;
        Ok((resolved.workspace.path != checkout).then_some(resolved.workspace.path))
    }

    /// The workspace a launch runs in: the checkout, or a ticket worktree.
    ///
    /// Never called under the admission lock because it performs git I/O.
    fn resolve_workspace(
        &self,
        req: &StartRequest,
        origin: &Origin,
        project: &crate::projects::Project,
    ) -> anyhow::Result<ResolvedWorkspace> {
        if let Some(requested) = &req.workspace {
            return self.resolve_requested_workspace(requested, project);
        }
        if let Some(test) = flow_test_checkout(req, origin, project) {
            return Ok(ResolvedWorkspace {
                workspace: project_workspace(&test),
                warnings: Vec::new(),
            });
        }
        let checkout = project_workspace(&project.path);
        let unchanged = |warnings: Vec<String>| ResolvedWorkspace {
            workspace: checkout.clone(),
            warnings,
        };
        if origin.is(OriginKind::Ui) {
            return Ok(unchanged(Vec::new()));
        }
        let requested = req
            .worktree
            .as_deref()
            .map(str::trim)
            .filter(|key| !key.is_empty());
        let ci_feature = (origin.is(OriginKind::Ci))
            .then(|| req.inputs.as_ref()?.get(FEATURE_INPUT).cloned())
            .flatten();
        let Some(vault) = self.configured_vault()? else {
            let warnings = requested
                .map(|_| vec![WARNING_WORKTREE_NO_VAULT.to_string()])
                .unwrap_or_default();
            return Ok(unchanged(warnings));
        };
        let project_path = Path::new(&project.path);
        let repo = aidp_core::vault::repo_segment(project_path);
        if let Some(key) = requested {
            let copy = aidp_tickets::config::load(&vault.root)
                .dispatcher
                .worktree_copy;
            let base = aidp_tickets::store::TicketStore::open(&vault.root)
                .ok()
                .and_then(|store| worktrees::ticket_base(&store, key));
            let ensured = worktrees::ensure_based(
                self.runner.as_ref(),
                project_path,
                &vault.root,
                &repo,
                key,
                &copy,
                base.as_deref(),
            )
            .map_err(|error| match error {
                worktrees::EnsureError::BranchCheckedOutElsewhere { .. } => {
                    anyhow::Error::new(WorktreeRefused {
                        slug: error.slug(),
                        detail: error.to_string(),
                    })
                }
                other => anyhow!(other),
            })?;
            self.bus.emit(
                EVENT_WORKTREE_CREATED,
                json!({
                    FIELD_KEY: key,
                    FIELD_PROJECT: project.id,
                    FIELD_PATH: ensured.workspace.path,
                    FIELD_BRANCH: ensured.workspace.branch,
                    FIELD_REUSED: ensured.reused,
                }),
            );
            return Ok(ResolvedWorkspace {
                workspace: ensured.workspace,
                warnings: Vec::new(),
            });
        }
        let existing = ci_feature.and_then(|feature| {
            worktrees::existing_for_branch(
                self.runner.as_ref(),
                project_path,
                &vault.root,
                &repo,
                &worktrees::branch_for(&feature),
            )
        });
        Ok(match existing {
            Some(workspace) => ResolvedWorkspace {
                workspace,
                warnings: Vec::new(),
            },
            None => unchanged(Vec::new()),
        })
    }

    /// try_shutdown kills the agent then marks it orphaned, and this races that mark.
    /// Only an unsuccessful or cancelled exit during shutdown orphans; a successful one stays done.
    fn finish(self: &Arc<Self>, id: &str, live: &Live, code: Option<i32>, cancelled: bool) {
        let err = live.last_turn_error.load(Ordering::SeqCst);
        live.workflow_stop.store(true, Ordering::SeqCst);
        let success = code == Some(0) && !err && !cancelled;
        let provider_error = lock(&live.provider_error).clone();
        let quota_error =
            !cancelled && !success && self.note_session_end(id, provider_error.as_deref());
        let record_exit = |r: &mut SessionRecord| {
            r.exit_code = code;
            r.ended_at.get_or_insert_with(now_iso);
            r.pending_question = None;
        };
        let shutting_down = self.shutting_down.load(Ordering::SeqCst);
        if shutting_down && self.requeue_for_restart(id, cancelled) {
            self.release_live(id);
            return;
        }
        let ended = if !success && shutting_down {
            SessionEvent::DaemonRestarted { resumable: false }
        } else {
            SessionEvent::Exited { success }
        };
        let moved = self.transition_best_effort(id, ended, record_exit);
        match moved {
            Some(Err(SessionReject::Illegal)) => {
                self.release_live(id);
                if let Some(rec) = self.snapshot(id) {
                    self.record_outcome(&rec, quota_error);
                }
                return;
            }
            Some(Err(_)) => {
                self.update(id, record_exit);
            }
            _ => {}
        }
        let rec = self.snapshot(id);
        self.release_live(id);
        if let Some(rec) = rec {
            self.record_outcome(&rec, quota_error);
            let mut d = Self::summary(&rec);
            d["exitCode"] = json!(code);
            d["costUsd"] = json!(rec.cost_usd);
            d["turns"] = json!(rec.turns);
            d["lastText"] = json!(rec.last_text);
            d["usage"] = json!(rec.usage);
            self.bus.emit(EVENT_SESSION_ENDED, d);
            self.run_end_hook(&rec);
            self.dequeue_next(&workspace_key_of(&rec), &rec.project_id);
        }
    }

    /// Forgets the live state of session `id` once its agent thread is done with it.
    fn release_live(&self, id: &str) {
        let released = lock(&self.live).remove(id);
        if let Some(live) = released {
            lock(&live.log).close();
        }
        lock(&self.session_writer_groups).remove(id);
        self.evict_if_idle(id);
    }

    /// Takes and runs the hook registered for `rec`, outside every lock.
    fn run_end_hook(&self, rec: &SessionRecord) {
        let hook = lock(&self.end_hooks).remove(&rec.id);
        if let Some(hook) = hook {
            hook(rec);
        }
    }

    /// Runs `hook` once when session `id` ends; at once when it already ended.
    pub fn on_end(&self, id: &str, hook: SessionEndHook) {
        lock(&self.end_hooks).insert(id.to_string(), hook);
        if let Some(rec) = self.snapshot(id).filter(|rec| rec.ended_at.is_some()) {
            self.run_end_hook(&rec);
        }
    }

    /// Names what occupies `workspace_key`: a live session, else a held writer; `None` when free.
    pub fn workspace_holder(&self, workspace_key: &str) -> Option<String> {
        let live_ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        let session = {
            let idx = lock(&self.index);
            live_ids.into_iter().find(|id| {
                idx.get(id)
                    .is_some_and(|rec| workspace_key_of(rec) == workspace_key)
            })
        };
        match session {
            Some(id) => Some(format!("{HOLDER_SESSION_PREFIX}{id}")),
            None => lock(&self.held_workspaces)
                .get(workspace_key)
                .map(|stage| match stage {
                    Some(name) => format!("{HOLDER_WORKFLOW_STAGE} {name}"),
                    None => HOLDER_WORKFLOW_STAGE.to_string(),
                }),
        }
    }

    /// Moves the live session `id` to `queued` with its replay row so the next start relaunches it.
    /// False, changing nothing, unless the shutdown killed its agent (`killed`) and it is eligible.
    fn requeue_for_restart(&self, id: &str, killed: bool) -> bool {
        let providers = lock(&self.providers).clone();
        let requeued = {
            let mut idx = lock(&self.index);
            let Some(mut rec) = idx.get(id).cloned() else {
                return false;
            };
            if rec.resumed && rec.status == SessionStatus::Queued {
                return true;
            }
            if !killed {
                return false;
            }
            let Some(request) = crate::session_resume::relaunch_request(
                &self.database,
                &providers,
                &self.projects,
                &rec,
            ) else {
                return false;
            };
            let previous = rec.status;
            let event = SessionEvent::DaemonRestarted { resumable: true };
            if apply_machine(&mut rec, event).is_err() {
                return false;
            }
            rec.pending_question = None;
            let queued = crate::session_resume::queued_launch(&rec, request);
            if let Err(error) =
                crate::session_db::save_requeued(&self.database, &rec, previous, event, &queued)
            {
                error!("cannot requeue session {}: {error:#}", rec.id);
                return false;
            }
            idx.insert(id.to_string(), rec);
            true
        };
        if requeued {
            self.emit_updated(id);
        }
        requeued
    }

    /// Launches the queued sessions the previous stop left to resume; a no-op when there is none.
    pub fn drain_resumed(self: &Arc<Self>) {
        let waiting = self.queue.list(None).into_iter().any(|entry| {
            self.snapshot(&entry.id)
                .is_some_and(|record| record.resumed)
        });
        if waiting {
            self.drain_queue();
        }
    }

    /// The provider session id a resumed session continues, after the provider agrees it can.
    fn own_session_id(
        provider: &Arc<dyn AgentProvider>,
        record: &SessionRecord,
    ) -> anyhow::Result<String> {
        if !provider.capabilities().resume {
            bail!(crate::models::constants::session_resume::RESUME_UNSUPPORTED);
        }
        let session_id = record
            .session_id_for_resume()
            .ok_or_else(|| anyhow!(crate::models::constants::session_resume::RESUME_MISSING))?;
        provider
            .validate_session_id(&session_id)
            .map_err(session_error)?;
        Ok(session_id)
    }

    /// Starts queued launches the ceilings admit without a session having ended; a no-op when the
    /// queue is empty or the manager is shutting down.
    pub fn drain_queue(self: &Arc<Self>) {
        if self.queue.depth() == 0 {
            return;
        }
        self.dequeue_next("", "");
    }

    /// Replays queued launches after a session ended, while the ceilings admit one; never panics.
    /// Entries without a workspace key wait on the project id.
    fn dequeue_next(self: &Arc<Self>, workspace_key: &str, project_id: &str) {
        while !self.shutting_down.load(Ordering::SeqCst) {
            let Some(entry) = self.take_admissible(workspace_key, project_id) else {
                return;
            };
            if !self.replay_queued(entry) {
                return;
            }
        }
    }

    /// Removes the next queued launch the lane and global ceilings admit, by its own queue id.
    fn take_admissible(&self, workspace_key: &str, project_id: &str) -> Option<QueuedLaunch> {
        let gate = lock(&self.admission);
        let (writer_keys, read_only_keys) = self.running_lane_keys();
        let gateway = aidp_core::settings::current().gateway.clone();
        if crate::queue::admit_global(lock(&self.live).len(), gateway.max_live_sessions())
            == Admission::Queue
        {
            return None;
        }
        let lane_admits = |key: &str, c: &QueuedLaunch| {
            crate::queue::admit_lane(
                key,
                queued_read_only(c),
                queued_writer_group(c).as_deref(),
                &writer_keys,
                &read_only_keys,
                gateway.read_only_sessions(),
            ) == Admission::Start
        };
        let own = self
            .next_queued(workspace_key, project_id)
            .filter(|c| lane_admits(workspace_key, c));
        let candidate = own.or_else(|| {
            self.queue.list(None).into_iter().find(|c| {
                let key = c.workspace_key.clone().or_else(|| {
                    self.projects
                        .get(&c.project_id)
                        .map(|project| project_workspace(&project.path).key())
                });
                key.is_some_and(|key| lane_admits(&key, c))
            })
        })?;
        let entry = self.queue.take(&candidate.id);
        drop(gate);
        entry
    }

    /// Launches the session of a claimed entry and emits `session.dequeued`; a failure ends it `failed`.
    /// False when the ceilings sent it back to waiting.
    fn replay_queued(self: &Arc<Self>, entry: QueuedLaunch) -> bool {
        let project_id = entry.project_id.clone();
        let outcome = serde_json::from_value::<StartRequest>(entry.request.clone())
            .map_err(anyhow::Error::from)
            .and_then(|req| self.launch(req, Some(entry.clone())));
        match outcome {
            Ok(Launch::Started(rec)) => {
                self.bus.emit(
                    EVENT_DEQUEUED,
                    json!({
                        "queueId": entry.id,
                        "projectId": project_id,
                        "reason": DEQUEUE_STARTED,
                        "sessionId": rec.id,
                    }),
                );
                true
            }
            Ok(Launch::Queued(waiting)) => {
                self.requeue_if_queued(*waiting);
                false
            }
            Err(error) if error.to_string() == QUEUED_SESSION_GONE => true,
            Err(error)
                if self.shutting_down.load(Ordering::SeqCst)
                    && self.requeue_if_queued(entry.clone()) =>
            {
                warn!(session = %entry.id, %error, "queued launch left queued at shutdown");
                false
            }
            Err(error) => {
                error!(
                    "queued launch {} for project {project_id} failed to start: {error}",
                    entry.id
                );
                let text = error.to_string();
                let record_error =
                    |record: &mut SessionRecord| record.last_text = Some(text.clone());
                let _ = self.transition_best_effort(
                    &entry.id,
                    SessionEvent::LaunchFailed,
                    record_error,
                );
                self.emit_updated(&entry.id);
                self.bus.emit(
                    EVENT_DEQUEUED,
                    json!({
                        "queueId": entry.id,
                        "projectId": project_id,
                        "reason": DEQUEUE_FAILED,
                        "error": text,
                    }),
                );
                true
            }
        }
    }

    /// Lists `entry` again when its session is still `queued`; false when it left that status or is gone.
    fn requeue_if_queued(&self, entry: QueuedLaunch) -> bool {
        let idx = lock(&self.index);
        let queued = idx
            .get(&entry.id)
            .is_some_and(|record| record.status == SessionStatus::Queued);
        if queued {
            self.queue.requeue(entry);
        }
        queued
    }

    /// The launch that [`Self::dequeue_next`] would take: one waiting on the workspace, else on the project.
    fn next_queued(&self, workspace_key: &str, project_id: &str) -> Option<QueuedLaunch> {
        let waiting = self.queue.list(None);
        [workspace_key, project_id].into_iter().find_map(|key| {
            waiting
                .iter()
                .find(|entry| entry.admission_key() == key)
                .cloned()
        })
    }

    pub fn queue_list(&self, project_id: Option<&str>) -> Vec<Value> {
        self.queue
            .list(project_id)
            .iter()
            .map(QueuedLaunch::public)
            .collect()
    }

    pub fn queue_depth(&self) -> usize {
        self.queue.depth()
    }

    pub fn queue_promote(&self, id: &str) -> Option<Value> {
        self.queue.promote(id).map(|q| q.public())
    }

    /// Cancels a waiting launch: a session that never started is deleted with its rows, one that
    /// already ran (a restart requeued it) ends `cancelled` and keeps its record and events.
    pub fn queue_cancel(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let _gate = lock(&self.admission);
        if self.snapshot(id).is_some_and(|record| record.has_run()) {
            return self.end_queued(id);
        }
        self.discard_queue_entry(id)
    }

    /// [`Self::queue_cancel`] that deletes the session whatever it did before.
    fn queue_discard(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let _gate = lock(&self.admission);
        self.discard_queue_entry(id)
    }

    /// Ends the queued session `id` that already ran as `cancelled`; the admission gate is held.
    fn end_queued(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let Some(entry) = self.queue.take(id) else {
            return Ok(None);
        };
        if !matches!(
            self.transition(id, SessionEvent::Cancel, |_| {}),
            Some(Ok(_))
        ) {
            self.queue.requeue(entry);
            bail!(LAUNCH_NOT_SAVED);
        }
        self.bus.emit(
            EVENT_DEQUEUED,
            json!({
                "queueId": entry.id,
                "projectId": entry.project_id,
                "reason": DEQUEUE_CANCELLED,
            }),
        );
        self.emit_updated(id);
        Ok(Some(entry.public()))
    }

    /// Deletes the never-started session of queue entry `id` with its rows; the admission gate is held.
    fn discard_queue_entry(&self, id: &str) -> anyhow::Result<Option<Value>> {
        let Some(cancelled) = self.queue.cancel(id)? else {
            return Ok(None);
        };
        lock(&self.index).remove(id);
        let _ = std::fs::remove_file(self.events_file(id));
        Ok(Some(cancelled.public()))
    }

    /// Deletes the `queued` session `record` that no list holds any more (its launch was claimed); the admission gate is held.
    fn discard_queued(&self, record: &SessionRecord) -> anyhow::Result<()> {
        {
            let mut idx = lock(&self.index);
            crate::session_db::delete(&self.database, &record.id)?;
            idx.remove(&record.id);
        }
        let _ = std::fs::remove_file(self.events_file(&record.id));
        self.bus.emit(
            EVENT_DEQUEUED,
            json!({
                "queueId": record.id,
                "projectId": record.project_id,
                "reason": DEQUEUE_CANCELLED,
            }),
        );
        Ok(())
    }

    pub fn start(self: &Arc<Self>, req: StartRequest) -> anyhow::Result<Launch> {
        self.launch(req, None)
    }

    /// Starts `req`, or queues it as a `queued` session; with a claimed `existing` entry it launches
    /// that entry's session instead and returns `Launch::Queued` when the ceilings still refuse it.
    #[tracing::instrument(
        skip_all,
        fields(run_id = tracing::field::Empty, ticket_key = tracing::field::Empty, session_id = tracing::field::Empty)
    )]
    fn launch(
        self: &Arc<Self>,
        mut req: StartRequest,
        existing: Option<QueuedLaunch>,
    ) -> anyhow::Result<Launch> {
        self.refuse_reserved_env(&req.env)?;
        AgentSpec {
            mcp_servers: req.mcp_servers.clone(),
            denied_shell_commands: req.denied_shell_commands.clone(),
            denied_mcp_tools: req.denied_mcp_tools.clone(),
            ..AgentSpec::default()
        }
        .validate_policy()?;
        let resuming = existing
            .as_ref()
            .and_then(|entry| self.snapshot(&entry.id))
            .filter(|record| record.resumed);
        if let Some(record) = &resuming {
            req.resume_from = None;
            req.external = None;
            req.context_from = None;
            req.prompt = Some(record.prompt.clone());
            req.inputs = record.inputs.clone();
            req.provider = record.provider.clone();
            req.permission_mode = record
                .effective_permission_mode
                .clone()
                .filter(|mode| PermissionMode::parse(mode).is_some())
                .or(req.permission_mode);
            req.max_budget_usd = record
                .max_budget_usd
                .map(|max| (max - record.cost_usd.unwrap_or(0.0)).max(0.0));
        }
        if req.external != Some(true) {
            if let Some(parent) = req.resume_from.as_deref().and_then(|id| self.snapshot(id)) {
                let parent_provider = parent.provider.as_deref().unwrap_or(LEGACY_PROVIDER);
                if req.provider.as_deref().is_some_and(|provider| {
                    provider != parent_provider && provider != AUTO_PROVIDER
                }) {
                    bail!(crate::models::constants::session_resume::RESUME_PROVIDER_MISMATCH);
                }
                req.provider = Some(parent_provider.to_string());
                if req.mcp_config_id.is_none() {
                    req.mcp_config_id = parent.mcp_config_id;
                }
                req.headless |= parent.headless;
            }
        }
        let mcp_configuration = self
            .mcp_configurations
            .resolve(req.mcp_config_id.as_deref())?;
        let project = self.projects.get(&req.project_id).ok_or_else(|| {
            crate::session_error::SessionError::NotFound("project not found".to_string())
        })?;
        let engine = req
            .engine
            .clone()
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| {
                if req.template_id.is_some() {
                    ENGINE_WORKFLOW.to_string()
                } else {
                    ENGINE_PROMPT.to_string()
                }
            });
        if engine != ENGINE_PROMPT
            && req
                .template_id
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .is_none()
        {
            bail!("templateId is required");
        }
        if engine == ENGINE_PROMPT
            && req
                .prompt
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .is_none()
        {
            bail!("prompt is required");
        }
        if let Some(m) = req.permission_mode.as_deref().filter(|m| !m.is_empty()) {
            validate_permission_mode(m)?;
        }
        if let Some(e) = req.effort.as_deref().filter(|e| !e.is_empty()) {
            validate_effort(e)?;
        }
        if let Some(m) = req.model.as_deref().filter(|m| !m.is_empty()) {
            validate_model(m)?;
        }
        let route_request = RouteRequest {
            role: req
                .route_role
                .clone()
                .unwrap_or_else(|| AgentRole::Executor.as_str().to_string()),
            tier: req.model.clone().filter(|model| !model.is_empty()),
            kind: if req.route_stage.is_some() {
                RouteKind::Stage
            } else {
                RouteKind::Session
            },
            template: req.template_id.clone(),
            stage: req.route_stage.clone(),
            prompt_chars: req.prompt.as_deref().map_or(0, |text| text.chars().count()),
            text: req.prompt.clone().unwrap_or_default(),
        };
        let permission_mode = launch_permission_mode(req.permission_mode.as_deref(), req.headless)?;
        let profile = SessionProfile::from_env(&req.env);
        let allowed_push_branch = req
            .env
            .get(ALLOWED_PUSH_BRANCH_ENV)
            .filter(|_| profile == SessionProfile::Autonomous)
            .cloned();
        let screening_spec = AgentSpec {
            permission_mode,
            mcp_configuration: mcp_configuration.clone(),
            strict_mcp_config: req.strict_mcp_config,
            mcp_servers: req.mcp_servers.clone(),
            denied_shell_commands: req.denied_shell_commands.clone(),
            denied_mcp_tools: req.denied_mcp_tools.clone(),
            max_budget_usd: req.max_budget_usd,
            allowed_tools: req.allowed_tools.clone(),
            autonomous: profile == SessionProfile::Autonomous,
            allowed_push_branch: allowed_push_branch.clone(),
            ..AgentSpec::default()
        };
        let LaunchProvider {
            provider,
            model: launch_model,
            decision,
        } = self.resolve_launch_provider(
            req.model.as_deref().filter(|m| !m.is_empty()),
            req.provider.as_deref().filter(|p| !p.is_empty()),
            &route_request,
            Some(&screening_spec),
        )?;
        let resume_session_id = match &resuming {
            Some(record) => Some(Self::own_session_id(&provider, record)?),
            None => self.resume_session_id(&provider, &req, &project)?,
        };

        let id = existing
            .as_ref()
            .map_or_else(new_id, |entry| entry.id.clone());
        let span = tracing::Span::current();
        span.record(FIELD_SESSION_ID, id.as_str());
        if let Some(ticket_key) = req.origin.as_ref().and_then(|o| o.r#ref.as_deref()) {
            span.record(FIELD_TICKET_KEY, ticket_key);
        }

        let mut chain_depth: Option<u32> = None;
        let mut chain_block = String::new();
        let mut resolved_max_budget_usd = req.max_budget_usd;
        if let Some(pid) = &req.context_from {
            if let Some(parent) = self.snapshot(pid) {
                let mut ancestry: Vec<String> = Vec::new();
                let mut cursor = Some(parent.clone());
                let mut steps = 0u32;
                while let Some(cur) = cursor {
                    ancestry.push(cur.id.clone());
                    steps += 1;
                    if steps > max_chain_depth() + 2 {
                        break;
                    }
                    cursor = match &cur.context_from {
                        Some(next_id) => self.snapshot(next_id),
                        None => None,
                    };
                }

                match decide_chain(&id, &ancestry, parent.chain_depth.unwrap_or(0)) {
                    ChainDecision::Cycle(cycle_id) => {
                        bail!("cannot chain: cycle through session {cycle_id}");
                    }
                    ChainDecision::TooDeep { depth, max } => {
                        bail!("cannot chain: depth {depth} exceeds the maximum {max}");
                    }
                    ChainDecision::Admit { depth } => {
                        chain_depth = Some(depth);
                        resolved_max_budget_usd =
                            inherit_budget(parent.max_budget_usd, req.max_budget_usd);
                        if let Some(run_ref) =
                            crate::runs::resolve_run(&parent.cwd, parent.workflow_run_id.as_deref())
                        {
                            if !crate::runs::run_is_gate_blocked(&run_ref.run_dir) {
                                if let Some(artefacts) =
                                    crate::runs::read_chain_artefacts(&run_ref.run_dir)
                                {
                                    chain_block = crate::runs::build_context_block(&artefacts);
                                }
                            }
                        }
                    }
                }
            }
        }

        let generation = self
            .runtime_environment()
            .get(SKILL_ROOT_ENV)
            .map(|root| crate::paths::configured_skill_generation(Path::new(root)))
            .unwrap_or_else(skill_generation);
        let prompt = build_prompt(&req, &engine, &generation);
        let prompt = if chain_block.is_empty() {
            prompt
        } else {
            format!("{prompt}\n\n{chain_block}")
        };
        let mode = permission_mode.as_wire_str().to_string();
        let origin = req
            .origin
            .clone()
            .unwrap_or_else(|| Origin::new(OriginKind::Api.as_str()));
        let auto_close = req.auto_close.unwrap_or(!origin.is(OriginKind::Ui));

        let ask_questions = req
            .env
            .contains_key(crate::models::constants::agent_jobs::ENV_RUN);
        let additional_allowed_tools = crate::rag_mcp::allowed_tools(req.rag_project.as_deref());

        let gates: Vec<&str> = req
            .auto_approve_gates
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(String::as_str)
            .filter(|g| !g.trim().is_empty())
            .collect();
        let mut extra_env: Vec<(String, String)> = Vec::new();
        if !gates.is_empty() {
            extra_env.push((AUTO_APPROVE_GATES_ENV.to_string(), gates.join(",")));
        }
        let runtime_environment = self.runtime_environment();
        let configured_binary = runtime_environment.get(crate::aidp_bin::AIDP_BIN_ENV);
        if let Some(binary) = configured_binary {
            extra_env.extend(crate::aidp_bin::resolve_child_env(
                Some(binary.into()),
                std::env::current_exe(),
                runtime_environment
                    .get(crate::aidp_bin::PATH_ENV)
                    .map(Into::into),
            )?);
        } else {
            extra_env.extend(crate::aidp_bin::child_env_from_process()?);
        }
        extra_env.extend(req.env.iter().map(|(k, v)| (k.clone(), v.clone())));
        if let Some(environment) = lock(&self.runtime_environment).as_ref() {
            extra_env.extend(
                environment
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone())),
            );
        }
        if req.headless {
            use crate::models::constants::launch_policy::{
                HEADLESS_SESSION_ENV, HEADLESS_SESSION_VALUE,
            };
            extra_env.push((
                HEADLESS_SESSION_ENV.to_string(),
                HEADLESS_SESSION_VALUE.to_string(),
            ));
        }

        let env_remove = self.strip_foreign_env(&provider, &mut extra_env);
        let additional_mcp_configuration = req
            .rag_project
            .as_deref()
            .and_then(|project| crate::rag_mcp::configuration(&extra_env, project))
            .map(Arc::new);
        let mut agent_spec = AgentSpec {
            mcp_configuration,
            additional_mcp_configuration,
            model: launch_model,
            effort: req.effort.clone(),
            env: extra_env.iter().cloned().collect(),
            env_remove,
            permission_mode,
            headless: req.headless,
            resume_session_id,
            max_budget_usd: resolved_max_budget_usd,
            allowed_tools: req.allowed_tools.clone(),
            additional_allowed_tools,
            add_dirs: req.add_dirs.clone(),
            strict_mcp_config: req.strict_mcp_config,
            mcp_servers: req.mcp_servers.clone(),
            denied_shell_commands: req.denied_shell_commands.clone(),
            denied_mcp_tools: req.denied_mcp_tools.clone(),
            ask_questions,
            autonomous: profile == SessionProfile::Autonomous,
            allowed_push_branch,
            ..AgentSpec::default()
        };
        provider.validate_spec(&agent_spec)?;
        let unenforced = provider.unenforced_restrictions(&agent_spec);

        let resolved = match &resuming {
            Some(record) => ResolvedWorkspace {
                workspace: record
                    .workspace
                    .clone()
                    .unwrap_or_else(|| project_workspace(&record.cwd)),
                warnings: record.warnings.clone(),
            },
            None => self.resolve_workspace(&req, &origin, &project)?,
        };
        let workspace = resolved.workspace;
        agent_spec.work_dir.clone_from(&workspace.path);
        if resuming.is_some() && !workspace.path.is_dir() {
            bail!(crate::models::constants::session_resume::RESUME_WORKSPACE_GONE);
        }
        let workspace_key = workspace.key();
        let start_sha = crate::changes::head(&workspace.path);
        let mut warnings = resolved.warnings;
        for rule in unenforced {
            if !warnings.contains(&rule) {
                warnings.push(rule);
            }
        }
        let mut rec = SessionRecord {
            mcp_config_id: req.mcp_config_id.clone(),
            id: id.clone(),
            provider: Some(provider.id().to_string()),
            provider_session_id: None,
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            cwd: workspace.path.to_string_lossy().to_string(),
            engine: engine.clone(),
            template_id: req.template_id.clone(),
            target: req.target.clone(),
            inputs: req.inputs.clone(),
            prompt: prompt.clone(),
            permission_mode: mode.clone(),
            effective_permission_mode: None,
            model: req.model.clone(),
            effort: req.effort.clone(),
            max_budget_usd: resolved_max_budget_usd,
            status: SessionStatus::Queued,
            started_at: now_iso(),
            ended_at: None,
            exit_code: None,
            claude_session_id: None,
            resumed_from: req.resume_from.clone(),
            resumed: false,
            cost_usd: None,
            cost_base_usd: None,
            turns: 0,
            last_text: None,
            pending_question: None,
            origin: origin.clone(),
            automation_id: req.automation_id.clone(),
            automation_run_id: req.automation_run_id.clone(),
            workflow_run_id: None,
            event_count: 0,
            auto_close,
            usage: None,
            title: resolve_title(&req),
            pinned: false,
            archived: false,
            unread: false,
            start_sha,
            context_from: req.context_from.clone(),
            chain_depth,
            workspace: Some(workspace.clone()),
            warnings,
            headless: req.headless,
            context: None,
            tasks: Vec::new(),
        };
        rec.use_plain_paths();

        let one_session_per_project_gate = lock(&self.admission);
        if self.shutting_down.load(Ordering::SeqCst) {
            drop(one_session_per_project_gate);
            return Err(crate::session_error::SessionError::ShuttingDown.into());
        }
        let read_only = permission_mode == PermissionMode::Plan;
        let (writer_keys, read_only_keys) = self.running_lane_keys();
        let writer_group = req.shared_writer_group.as_deref();
        let live_sessions = lock(&self.live).len();
        let gateway = aidp_core::settings::current().gateway.clone();
        let lane_busy = crate::queue::admit_lane(
            &workspace_key,
            read_only,
            writer_group,
            &writer_keys,
            &read_only_keys,
            gateway.read_only_sessions(),
        ) == Admission::Queue;
        if lane_busy
            || crate::queue::admit_global(live_sessions, gateway.max_live_sessions())
                == Admission::Queue
        {
            if let Some(entry) = existing {
                drop(one_session_per_project_gate);
                return Ok(Launch::Queued(Box::new(QueuedLaunch {
                    workspace_key: Some(workspace_key),
                    ..entry
                })));
            }
            let entry = QueuedLaunch {
                id: id.clone(),
                project_id: rec.project_id.clone(),
                project_name: rec.project_name.clone(),
                template_id: req.template_id.clone(),
                target: req.target.clone(),
                engine: rec.engine.clone(),
                priority: req.priority.unwrap_or(0),
                status: SessionStatus::Queued.as_str().to_string(),
                queued_at: rec.started_at.clone(),
                origin: rec.origin.clone(),
                workspace_key: Some(workspace_key),
                reason: Some(if lane_busy {
                    crate::queue::queue_reason(read_only)
                } else {
                    crate::models::enums::queue_reason::QueueReason::GlobalCeiling
                }),
                request: serde_json::to_value(&req)?,
            };
            let entry = self.queue.enqueue(entry, &rec)?;
            lock(&self.index).insert(id, rec);
            drop(one_session_per_project_gate);
            return Ok(Launch::Queued(Box::new(entry)));
        }
        if existing.is_some() {
            let mut launching = rec.clone();
            launching.status = SessionStatus::Starting;
            let keep_stored = resuming.is_some();
            let launched = self.transition(&id, SessionEvent::Launch, |stored| {
                if keep_stored {
                    stored.cost_base_usd = stored.cost_usd;
                    for warning in &launching.warnings {
                        if !stored.warnings.contains(warning) {
                            stored.warnings.push(warning.clone());
                        }
                    }
                    return;
                }
                let (prompt, inputs, title) = (
                    std::mem::take(&mut stored.prompt),
                    stored.inputs.take(),
                    stored.title.take(),
                );
                let (pinned, archived, unread) = (stored.pinned, stored.archived, stored.unread);
                *stored = launching;
                stored.prompt = prompt;
                stored.inputs = inputs;
                stored.title = title;
                (stored.pinned, stored.archived, stored.unread) = (pinned, archived, unread);
            });
            match launched {
                Some(Ok(_)) => {}
                Some(Err(SessionReject::NotSaved)) => bail!(LAUNCH_NOT_SAVED),
                _ => bail!(QUEUED_SESSION_GONE),
            }
        }

        if let Some(decision) = &decision {
            let run_id = req.env.get(crate::models::constants::agent_jobs::ENV_RUN);
            self.record_decision(
                &id,
                &route_request,
                decision,
                Some(&id),
                run_id.map(String::as_str),
            );
            lock(&self.routing).routed.insert(id.clone());
        }
        let handle = match provider.start(agent_spec) {
            Ok(handle) => handle,
            Err(error) => {
                if decision.is_some() {
                    lock(&self.routing).routed.remove(&id);
                    let line = crate::routing::outcome_record(
                        &id,
                        provider.id(),
                        SessionStatus::Failed,
                        false,
                        None,
                    );
                    crate::routing::append_record(&self.state_dir, &line);
                }
                return Err(error.into());
            }
        };
        if existing.is_some() {
            let started = self.transition(&id, SessionEvent::Started, |_| {});
            if !matches!(started, Some(Ok(_))) {
                let _ = handle.cancel();
                let _ = handle.wait();
                let exited = SessionEvent::Exited { success: false };
                let _ = self.transition_best_effort(&id, exited, |_| {});
                drop(one_session_per_project_gate);
                self.emit_updated(&id);
                match started {
                    Some(Err(SessionReject::NotSaved)) => bail!(LAUNCH_NOT_SAVED),
                    _ => bail!(QUEUED_SESSION_GONE),
                }
            }
        }
        rec.status = SessionStatus::Running;
        let (events, control) = handle.split();
        let live = Arc::new(Live {
            handle: Mutex::new(Some(control)),
            events: Mutex::new(crate::models::EventWindow::default()),
            log: Mutex::new(crate::models::event_log::EventLog::new(
                self.events_file(&id),
            )),
            last_turn_error: AtomicBool::new(false),
            provider_error: Mutex::new(None),
            workflow_runs: Mutex::new(HashSet::new()),
            workflow_stop: Arc::new(AtomicBool::new(false)),
            permission_requests: Mutex::new(std::collections::VecDeque::new()),
        });
        if let Some(group) = req
            .shared_writer_group
            .as_ref()
            .filter(|name| !name.is_empty())
        {
            lock(&self.session_writer_groups).insert(id.clone(), group.clone());
        }
        if existing.is_none() {
            self.save(&rec);
            lock(&self.index).insert(id.clone(), rec.clone());
        } else if let Some(stored) = self.snapshot(&id) {
            rec = stored;
        }
        if resuming.is_none() && rec.is_free_standing() {
            self.keep_launch_request(&id, &req);
        }
        lock(&self.live).insert(id.clone(), live.clone());
        drop(one_session_per_project_gate);

        self.bus.emit(EVENT_STARTED, Self::summary(&rec));

        if resuming.is_none() {
            self.send_initial_prompt(&id, &live, &prompt);
        }
        {
            let (mgr, live2, id2) = (self.clone(), live.clone(), id.clone());
            thread::spawn(move || {
                let (code, cancelled) = mgr.pump_agent_events(&id2, &live2, events);
                mgr.finish(&id2, &live2, code, cancelled);
            });
        }
        Ok(Launch::Started(Box::new(rec)))
    }

    /// Keeps `req` without the prompt and inputs the cold row already holds, so a clean restart can
    /// relaunch the session; a failure only makes it not resumable.
    fn keep_launch_request(&self, id: &str, req: &StartRequest) {
        let slim = StartRequest {
            prompt: None,
            inputs: None,
            ..req.clone()
        };
        let kept = serde_json::to_value(slim)
            .map_err(anyhow::Error::from)
            .and_then(|value| crate::session_db::save_launch_request(&self.database, id, &value));
        if !matches!(kept, Ok(true)) {
            warn!(session = %id, "launch request not kept: the session cannot resume after a restart");
        }
    }

    /// Sends the first prompt once the session is live, before its events are read; a failure becomes an error event.
    fn send_initial_prompt(&self, id: &str, live: &Live, prompt: &str) {
        if let Err(error) = Self::with_agent(live, |handle| handle.send_prompt(prompt)) {
            self.push_event(id, live, json!({ "kind": SessionEventKind::Error, "message": format!("{INITIAL_PROMPT_FAILED}: {error}") }));
        }
    }

    pub fn get(&self, id: &str) -> Option<SessionRecord> {
        self.snapshot(id)
    }

    /// Shallow update of `title`, `pinned`, `archived`, `unread`; unknown keys are ignored.
    /// A null or empty `title` clears it; `None` means unknown id.
    pub fn patch(&self, id: &str, body: &Value) -> Option<SessionRecord> {
        let was_archived = self.snapshot(id).map(|record| record.archived);
        let rec = self.update(id, |r| {
            if let Some(v) = body.get("title") {
                r.title = v
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
            }
            if let Some(b) = body.get("pinned").and_then(Value::as_bool) {
                r.pinned = b;
            }
            if let Some(b) = body.get("archived").and_then(Value::as_bool) {
                r.archived = b;
            }
            if let Some(b) = body.get("unread").and_then(Value::as_bool) {
                r.unread = b;
            }
            r.clone()
        })?;
        if was_archived == Some(false) && rec.archived && self.scratch_is_unused(&rec) {
            self.release_scratch_workspace(&rec);
        }
        self.bus.emit(EVENT_UPDATED, Self::summary(&rec));
        Some(rec)
    }

    pub fn list(
        &self,
        status: Option<SessionStatus>,
        project_id: Option<&str>,
        limit: usize,
    ) -> Vec<SessionRecord> {
        self.search(status, project_id, None, limit)
    }

    /// Same filters as `list`, plus a free-text `q` over title/template/target/projectName.
    pub fn search(
        &self,
        status: Option<SessionStatus>,
        project_id: Option<&str>,
        q: Option<&str>,
        limit: usize,
    ) -> Vec<SessionRecord> {
        self.query(&SessionQuery {
            status,
            project_id: project_id.map(str::to_string),
            text: q.map(str::to_string),
            limit: Some(if limit == 0 {
                DEFAULT_SEARCH_LIMIT
            } else {
                limit
            }),
            ..SessionQuery::default()
        })
    }

    /// The sessions matching `query`, newest first. Queued and running sessions are answered
    /// from memory; every other read is one SQL statement with the filters pushed down, and a
    /// row that is still open is replaced by its fresher in-memory copy.
    pub fn query(&self, query: &SessionQuery) -> Vec<SessionRecord> {
        let open_only = matches!(
            query.status,
            Some(SessionStatus::Queued | SessionStatus::Running | SessionStatus::WaitingUser)
        ) && query.from.is_none()
            && query.to.is_none()
            && query.ticket.is_none()
            && query.tickets.is_none()
            && !query.with_ticket;
        if open_only {
            let mut found: Vec<SessionRecord> = lock(&self.index)
                .values()
                .filter(|s| query.status.is_none_or(|st| s.status == st))
                .filter(|s| {
                    query
                        .project_id
                        .as_deref()
                        .is_none_or(|p| s.project_id == p)
                })
                .filter(|s| query.text.as_deref().is_none_or(|n| matches_q(s, n)))
                .cloned()
                .collect();
            found.sort_by(|a, b| b.started_at.cmp(&a.started_at));
            found.truncate(query.limit.unwrap_or(usize::MAX));
            return found;
        }
        let mut found = crate::session_db::query(&self.database, query);
        let idx = lock(&self.index);
        for record in &mut found {
            if let Some(fresh) = idx.get(&record.id) {
                *record = fresh.clone();
            }
        }
        found
    }

    /// Every session with an agent process, newest first; see [`SessionStatus::is_live`].
    pub fn live(&self) -> Vec<SessionRecord> {
        let mut found: Vec<SessionRecord> = lock(&self.index)
            .values()
            .filter(|rec| rec.status.is_live())
            .cloned()
            .collect();
        found.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        found
    }

    /// A paged, re-readable view of the sessions matching `query`; see [`SessionManager::paged`].
    pub fn stream(&self, query: SessionQuery) -> crate::models::SessionStream<'_> {
        crate::models::SessionStream {
            manager: self,
            query,
        }
    }

    /// The sessions matching `query`, newest first, one database page at a time, each replaced
    /// by its fresher in-memory copy when it is still open.
    pub fn paged(&self, query: &SessionQuery) -> Box<dyn Iterator<Item = SessionRecord> + '_> {
        Box::new(
            crate::session_db::pages(self.database.clone(), query).map(|record| {
                match lock(&self.index).get(&record.id) {
                    Some(fresh) => fresh.clone(),
                    None => record,
                }
            }),
        )
    }

    /// The sessions of ticket `key` plus every session started in the last days, which is what
    /// the share of a rate-limit window needs.
    pub fn ticket_window_records(&self, key: &str) -> Vec<SessionRecord> {
        let mut records = self.query(&SessionQuery {
            ticket: Some(key.to_string()),
            ..SessionQuery::default()
        });
        let since = chrono::Utc::now() - chrono::Duration::days(WINDOW_LOOKBACK_DAYS);
        let recent = self.query(&SessionQuery {
            from: Some(since.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
            ..SessionQuery::default()
        });
        for record in recent {
            if !records.iter().any(|known| known.id == record.id) {
                records.push(record);
            }
        }
        records
    }

    /// How many sessions are stored, past ones included.
    pub fn total(&self) -> usize {
        crate::session_db::count(&self.database)
    }

    pub fn running_count(&self) -> usize {
        lock(&self.live).len()
    }

    pub fn is_running(&self, id: &str) -> bool {
        lock(&self.live).contains_key(id)
    }

    /// The events of a session: everything in memory while nothing was evicted, else the tail of
    /// the JSONL log (at most [`MAX_SCAN_BYTES`] of it). Readers that follow a session page
    /// through [`SessionManager::events_page`] instead.
    pub fn events(&self, id: &str) -> Vec<Value> {
        self.flush_events(id);
        if let Some(l) = lock(&self.live).get(id).cloned() {
            let window = lock(&l.events);
            if window.first_index() == 0 {
                return window.snapshot();
            }
        }
        if lock(&self.index).contains_key(id) || crate::session_db::exists(&self.database, id) {
            read_jsonl(&self.events_file(id))
        } else {
            Vec::new()
        }
    }

    /// The next events after `cursor`, at most `limit`, and the cursor moved past them: from the
    /// in-memory window while the cursor is inside it, else from the JSONL log.
    pub fn events_page(&self, id: &str, cursor: &mut EventCursor, limit: usize) -> Vec<Value> {
        let live = lock(&self.live).get(id).cloned();
        if let Some(live) = &live {
            if let Some(events) = lock(&live.events).since(cursor.index, limit) {
                cursor.index += events.len();
                cursor.offset = None;
                return events;
            }
            lock(&live.log).flush();
        }
        let skip = if cursor.offset.is_some() {
            0
        } else {
            cursor.index
        };
        let page = read_jsonl_page::<Value>(&self.events_file(id), cursor.offset, skip, limit);
        match page.offset {
            Some(offset) => {
                cursor.index += page.lines;
                cursor.offset = Some(offset);
            }
            None => cursor.offset = None,
        }
        page.items
    }

    /// Markdown transcript for `GET /api/sessions/:id/export.md`. `None` for
    /// an unknown id; the caller turns that into a 404.
    pub fn export_markdown(&self, id: &str) -> Option<String> {
        let rec = self.get(id)?;
        let events = self.events(id);
        Some(render_markdown(&rec, &events))
    }

    fn live_of(&self, id: &str) -> anyhow::Result<Arc<Live>> {
        lock(&self.live)
            .get(id)
            .cloned()
            .ok_or_else(|| anyhow!("session not running"))
    }

    /// The live agent, cloned out of its mutex so a blocking call never holds the lock `cancel` needs.
    fn agent(live: &Live) -> Option<Arc<dyn AgentControl>> {
        lock(&live.handle).clone()
    }

    /// Runs `send` on the live agent of `live`; a session whose agent has exited has no input left.
    fn with_agent<T>(
        live: &Live,
        send: impl FnOnce(&dyn AgentControl) -> Result<T, AgentError>,
    ) -> anyhow::Result<T> {
        let handle = Self::agent(live).ok_or_else(|| anyhow!(INPUT_CLOSED))?;
        Ok(send(handle.as_ref())?)
    }

    /// `{ text }` for a free message, `{ answers: { "<question>": { answer, note? } } }` for a pending gate.
    pub fn reply(&self, id: &str, body: &Value) -> anyhow::Result<()> {
        let live = self.live_of(id)?;
        let rec = self
            .snapshot(id)
            .ok_or_else(|| anyhow!("session not found"))?;
        if let Some(expected) = body.get(crate::models::constants::question_reply::TOOL_USE_ID) {
            let pending_id = rec
                .pending_question
                .as_ref()
                .map(|question| question.tool_use_id.as_str());
            if expected.as_str().is_none() || expected.as_str() != pending_id {
                return Err(AgentError::Config(
                    crate::models::constants::question_reply::STALE_QUESTION.to_string(),
                )
                .into());
            }
        }
        if let Some(request_id) = rec
            .pending_question
            .as_ref()
            .and_then(|question| question.permission_request_id.as_deref())
        {
            let wording = crate::models::HostedPermissionWording::new(self.provider_label(id));
            let answer = body
                .get("answers")
                .and_then(|answers| answers.get(wording.question()))
                .and_then(|answer| answer.get("answer"))
                .and_then(Value::as_str)
                .ok_or_else(|| AgentError::Config(wording.invalid_answer()))?;
            let allow = match answer {
                hosted_permission::ALLOW => true,
                hosted_permission::DENY => false,
                _ => return Err(AgentError::Config(wording.invalid_answer()).into()),
            };
            Self::agent(&live)
                .ok_or_else(|| anyhow!(wording.invalid_request()))?
                .reply_permission(request_id, allow)?;
            {
                let mut requests = lock(&live.permission_requests);
                requests.pop_front();
                self.clear_question(id);
            }
            self.push_event(id, &live, json!({ "kind": SessionEventKind::UserReply, "toolUseId": request_id, "answers": body["answers"] }));
            if let Some(record) = self.snapshot(id) {
                self.bus.emit(EVENT_ANSWERED, Self::summary(&record));
            }
            self.show_hosted_permission(id, &live);
            return Ok(());
        }
        let attachments = parse_attachments(body)?;
        let images = crate::attachments::validate_and_build(&attachments)
            .map_err(|error| anyhow::Error::new(ApiRefusal::from(error)))?;
        if let (Some(pq), Some(answers)) = (
            &rec.pending_question,
            body.get("answers").filter(|a| a.is_object()),
        ) {
            let answered = agent_answers(&pq.questions, answers);
            let answered_id = pq.control_request_id.as_deref().unwrap_or(&pq.tool_use_id);
            Self::with_agent(&live, |handle| {
                handle.answer_question(answered_id, &answered)
            })?;
            self.push_event(
                id,
                &live,
                json!({ "kind": SessionEventKind::UserReply, "toolUseId": pq.tool_use_id, "answers": answers }),
            );
            self.clear_question(id);
            if let Some(rec) = self.snapshot(id) {
                self.bus.emit(EVENT_ANSWERED, Self::summary(&rec));
            }
            self.show_hosted_permission(id, &live);
            return Ok(());
        }
        let text = body["text"].as_str().filter(|t| !t.trim().is_empty());
        if text.is_some() || !images.is_empty() {
            Self::with_agent(&live, |handle| {
                handle.send_message(text.unwrap_or_default(), &images)
            })?;
            let event = UserMessageEvent {
                kind: SessionEventKind::UserMessage,
                text: text.unwrap_or_default().to_string(),
                attachments: images.len(),
            };
            self.push_event(id, &live, serde_json::to_value(event)?);
            return Ok(());
        }
        bail!("text or answers required")
    }

    /// Interrupt the current turn, keeping the session alive.
    pub fn interrupt(&self, id: &str) -> anyhow::Result<()> {
        let live = self.live_of(id)?;
        Self::with_agent(&live, |handle| handle.interrupt())?;
        self.push_event(
            id,
            &live,
            json!({ "kind": SessionEventKind::Log, "text": INTERRUPTED_LOG, "stream": SYSTEM_STREAM }),
        );
        Ok(())
    }

    pub fn cancel(&self, id: &str) -> anyhow::Result<()> {
        let Ok(live) = self.live_of(id) else {
            if self.queue_cancel(id)?.is_some() {
                return Ok(());
            }
            return self.cancel_unlaunched(id, true);
        };
        let effects = match self.transition_best_effort(id, SessionEvent::Cancel, |_| {}) {
            Some(Ok(effects)) => effects,
            _ => return Ok(()),
        };
        Self::close_input(&live);
        if kills_agent(&effects) {
            let attached = lock(&live.handle).is_some();
            Self::cancel_agent(&live)?;
            if !attached {
                let exited = SessionEvent::Exited { success: false };
                let _ = self.transition_best_effort(id, exited, |_| {});
            }
        }
        self.emit_updated(id);
        Ok(())
    }

    /// Cancels a session with no live agent: a queued one whose launch was claimed is deleted (or
    /// ended `cancelled` when `keep_run` and it already ran), one stuck starting ends cancelled.
    /// The gate keeps the launch from spawning while it decides.
    fn cancel_unlaunched(&self, id: &str, keep_run: bool) -> anyhow::Result<()> {
        let gate = lock(&self.admission);
        if self.is_running(id) {
            drop(gate);
            return self.cancel(id);
        }
        match self.snapshot(id) {
            Some(record) if record.status == SessionStatus::Queued => {
                if keep_run && record.has_run() {
                    let cancelled = self.transition_best_effort(id, SessionEvent::Cancel, |_| {});
                    drop(gate);
                    if matches!(cancelled, Some(Ok(_))) {
                        self.emit_updated(id);
                    }
                    return Ok(());
                }
                self.discard_queued(&record)
            }
            Some(record) if record.status == SessionStatus::Starting => {
                let exited = SessionEvent::Exited { success: false };
                let _ = self.transition_best_effort(id, SessionEvent::Cancel, |_| {});
                let _ = self.transition_best_effort(id, exited, |_| {});
                drop(gate);
                self.emit_updated(id);
                Ok(())
            }
            _ => {
                drop(gate);
                self.live_of(id).map(|_| ())
            }
        }
    }

    pub fn delete(&self, id: &str) -> bool {
        if !self.is_running(id) {
            match self.queue_discard(id) {
                Ok(Some(_)) => return true,
                Ok(None) => {}
                Err(error) => {
                    warn!(session = %id, "cannot delete queued session: {error:#}");
                    return false;
                }
            }
            let unlaunched = {
                let _gate = lock(&self.admission);
                self.snapshot(id)
                    .filter(|_| !self.is_running(id))
                    .map(|record| record.status)
            };
            match unlaunched {
                Some(SessionStatus::Starting) => return false,
                Some(SessionStatus::Queued) => return self.cancel_unlaunched(id, false).is_ok(),
                _ => {}
            }
        }
        if self.is_running(id) {
            let _ = self.cancel(id);
        }
        let cached = lock(&self.index).remove(id).is_some();
        let stored = crate::session_db::delete(&self.database, id).unwrap_or(false);
        if !cached && !stored {
            return false;
        }
        self.close_events(id);
        let _ = std::fs::remove_file(self.events_file(id));
        true
    }

    /// Drop every `orphaned` session and return the purged ids.
    /// Never call `self.delete()` here: it locks the index and would deadlock.
    pub fn purge_orphaned(&self) -> Vec<String> {
        let mut ids = crate::session_db::orphaned_ids(&self.database).unwrap_or_default();
        {
            let mut idx = lock(&self.index);
            for id in &ids {
                idx.remove(id);
                let _ = crate::session_db::delete(&self.database, id);
            }
        }
        ids.sort();
        if ids.is_empty() {
            return ids;
        }
        for id in &ids {
            let _ = std::fs::remove_file(self.events_file(id));
        }
        self.bus.emit(
            EVENT_PURGED,
            json!({ "count": ids.len(), "sessionIds": ids }),
        );
        ids
    }

    /// Mark the manager as shutting down and kill every live child.
    /// Holds the `admission` gate so a just-admitted session is fully registered first.
    pub fn shutdown(&self) {
        if let Err(error) = self.try_shutdown() {
            warn!(%error, "session manager shutdown could not confirm every agent stopped");
        }
    }

    /// Confirms agent cancellation and exit, retaining failed live handles for a retry.
    pub fn try_shutdown(&self) -> anyhow::Result<()> {
        let gate = lock(&self.admission);
        self.shutting_down.store(true, Ordering::SeqCst);
        let ids: Vec<String> = lock(&self.live).keys().cloned().collect();
        drop(gate);
        let mut lives = Vec::new();
        for id in ids {
            if let Ok(live) = self.live_of(&id) {
                lives.push((id, live));
            }
        }
        let failures = Mutex::new(Vec::new());
        thread::scope(|scope| {
            for (id, live) in &lives {
                let failures = &failures;
                scope.spawn(move || match Self::cancel_agent(live) {
                    Ok(stopped) => {
                        let killed = stopped == Some(ExitReason::Cancelled);
                        if !self.requeue_for_restart(id, killed) {
                            let event = SessionEvent::DaemonRestarted { resumable: false };
                            let orphaned = self.transition_best_effort(id, event, |_| {});
                            if matches!(orphaned, Some(Ok(_))) {
                                self.emit_updated(id);
                            }
                        }
                        lock(&live.handle).take();
                    }
                    Err(error) => {
                        lock(failures).push(format!("{id}: {error}"));
                    }
                });
            }
        });
        for (_, live) in &lives {
            lock(&live.log).flush();
        }
        let failures = lock(&failures);
        anyhow::ensure!(failures.is_empty(), "{}", failures.join("; "));
        Ok(())
    }
}

fn apply_machine(
    record: &mut SessionRecord,
    event: SessionEvent,
) -> Result<Vec<SessionEffect>, SessionReject> {
    let state = SessionMachineState {
        status: record.status,
        resumed: record.resumed,
    };
    let (next, effects) = SessionMachine::advance(state, event)?;
    record.status = next.status;
    record.resumed = next.resumed;
    if next.status.is_final() && record.ended_at.is_none() {
        record.ended_at = Some(now_iso());
    }
    Ok(effects)
}

/// True when the effects ask to kill the agent; the other effects need no handler yet.
fn kills_agent(effects: &[SessionEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        SessionEffect::KillAgent => true,
        SessionEffect::SpawnAgent | SessionEffect::NotifyEnded(_) => false,
    })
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

//! HTTP API and SSE of the daemon, one thread per request; the `/api` prefix is optional.
//! A request body is bounded by [`MAX_BODY_BYTES`], checked after the access gate.

mod automations;
mod dispatcher;
mod projects;
mod prs;
mod sessions;
mod system;
mod tickets;
mod usage;
mod worktrees;

use crate::automations::AutomationEngine;
use crate::bus::Bus;
use crate::crypto::{ct_eq, hmac_sha256_hex};
use crate::models::constants::http_status::{
    STATUS_ACCEPTED, STATUS_BAD_GATEWAY, STATUS_BAD_REQUEST, STATUS_CONFLICT, STATUS_FORBIDDEN,
    STATUS_GATEWAY_TIMEOUT, STATUS_INTERNAL, STATUS_LOCKED, STATUS_NOT_FOUND, STATUS_NO_CONTENT,
    STATUS_OK, STATUS_TOO_LARGE, STATUS_UNAUTHORIZED, STATUS_UNAVAILABLE, STATUS_UNSUPPORTED,
};
use crate::models::constants::runtime_api::TOKEN_REQUIRED;
use crate::models::constants::uploads::MAX_UPLOAD_BODY_BYTES;
use crate::models::enums::static_lookup::StaticLookup;
use crate::models::enums::{ApiStatus, SessionStatus};
use crate::models::pr_detail_context::PrDetailContext;
use crate::models::worktree_ensure_response::WorktreeEnsureResponse;
use crate::models::{AdoptRequest, ApiError};
use crate::observability::loggable_path;
use crate::paths::{skill_root, state_dir};
use crate::presets::Presets;
use crate::projects::{Project, Projects};
use crate::sessions::{Origin, SessionManager, SessionRecord, StartRequest};
use crate::time::{now_iso, now_ms};
use aidp_core::clock::{Clock, SystemClock};
use aidp_tickets::ledger::{self, Event};
use aidp_tickets::model::{self, Actor, Autopilot, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::note;
use aidp_tickets::store::{ListFilter, TicketStore};
use aidp_util::env::{ENV_ALLOWED_ORIGINS, ENV_UI_TOKEN};
use aidp_util::url::decode_query;
use anyhow::anyhow;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{
    channel, sync_channel, Receiver, RecvTimeoutError, SendError, Sender, SyncSender, TrySendError,
};
use std::sync::Arc;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
use tracing::{error, info, info_span, warn};

const KEY_PROVIDER: &str = "provider";
const WORKTREE_CAP_REASON: &str = "worktree_cap";
const TICKET_NOT_FOUND_MESSAGE: &str = "no such ticket";
const UNKNOWN_PROJECT_MESSAGE: &str = "no project registered for the ticket";
const DEFAULT_BODY_CAPACITY: usize = 8192;
const HEADER_CONTENT_TYPE: &str = "Content-Type";
const HEADER_CACHE_CONTROL: &str = "Cache-Control";
const HEADER_CONTENT_SECURITY_POLICY: &str = "Content-Security-Policy";
const HEADER_CONTENT_TYPE_OPTIONS: &str = "X-Content-Type-Options";
/// GitHub images do not change at a given URL: the browser keeps them a day, for this user only.
const CACHE_PRIVATE_DAY: &str = "private, max-age=86400";
const CSP_SANDBOX: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";
const NOSNIFF: &str = "nosniff";
const HEADER_ORIGIN: &str = "Origin";
const HEADER_VARY: &str = "Vary";
const HEADER_AUTHORIZATION: &str = "Authorization";
const HEADER_AIDP_TOKEN: &str = "X-Aidp-Token";
const HEADER_HUB_SIGNATURE: &str = "X-Hub-Signature-256";
const HEADER_GITHUB_EVENT: &str = "X-GitHub-Event";
const QUERY_REPO: &str = "repo";
const QUERY_REFRESH: &str = "refresh";
const QUERY_REFRESH_ON: &str = "1";
const HEADER_ALLOW_ORIGIN: &str = "Access-Control-Allow-Origin";
const HEADER_ALLOW_HEADERS: &str = "Access-Control-Allow-Headers";
const HEADER_ALLOW_METHODS: &str = "Access-Control-Allow-Methods";
const HEADER_ALLOW_MAX_AGE: &str = "Access-Control-Max-Age";
const CORS_MAX_AGE: &str = "86400";
const CORS_ALLOWED_HEADERS: &str = "Content-Type, Authorization, X-Aidp-Token";
const CONTENT_TYPE_JSON: &str = "application/json";
const CONTENT_TYPE_EVENT_STREAM: &str = "text/event-stream";
const CACHE_NO_CACHE: &str = "no-cache";
const BEARER_PREFIX: &str = "Bearer ";
const INVALID_HEADER_MESSAGE: &str = "valid header";
const SEGMENT_HOOKS: &str = "hooks";
const SEGMENT_EVENTS: &str = "events";
const ORIGIN_API: &str = "api";
const ORIGIN_UI: &str = "ui";
const ENGINE_PROMPT: &str = "prompt";
const ENV_HOOK_TOKEN: &str = "AIDP_HOOK_TOKEN";
const ENV_READ_ONLY: &str = "AIDP_READ_ONLY";
const ENV_MAX_BODY_BYTES: &str = "AIDP_MAX_BODY_BYTES";
/// Minimum `AIDP_UI_TOKEN` length to listen off-loopback.
const MIN_LAN_TOKEN_LEN: usize = 32;
const QUERY_ES: &str = "es";
const QUERY_LIMIT: &str = "limit";
const QUERY_STATUS: &str = "status";
const QUERY_PROJECT: &str = "project";
use crate::models::constants::launch_defaults::{
    PROVIDERS_CONFIG_INVALID, QUERY_PROVIDER, SEGMENT_LAUNCH_DEFAULTS,
};
use crate::models::constants::unified_sessions::{DEFAULT_LIMIT, ORIGIN_EXTERNAL, QUERY_ORIGIN};
const CACHE_INVALIDATOR_THREAD: &str = "cache-invalidator";
const MEMORY_EVENT_PREFIX: &str = "memory.";
const SESSION_NOT_FOUND: &str = "session not found";
const PROJECT_NOT_FOUND: &str = "project not found";
const HOME_NOT_FOUND: &str = "cannot locate the home directory";
const ROUTE_NOT_FOUND: &str = "not found";
const UNAUTHORIZED_MESSAGE: &str = "unauthorized";
const FORBIDDEN_ORIGIN_MESSAGE: &str = "forbidden origin";
const READ_ONLY_MESSAGE: &str = "read-only mode: set AIDP_READ_ONLY=0 to allow writes";
const INVALID_JSON_MESSAGE: &str = "invalid JSON body";
const NO_VAULT_MESSAGE: &str = "no vault configured";
const PATH_REQUIRED_MESSAGE: &str = "path is required";
const FLOWS_SEGMENT: &str = "flows";
const FLOWS_UNAVAILABLE_MESSAGE: &str = "flows unavailable: no vault";
const DEFAULT_RESUME_PROMPT: &str = "Continue the pipeline from where it stopped.";
const READ_ONLY_TRUE_VALUES: &[&str] = &["1", "true", "yes", "on"];

pub struct App {
    pub bus: Arc<Bus>,
    pub projects: Arc<Projects>,
    /// The remote-control servers this daemon spawned.
    pub remote_sessions: crate::remote_sessions::RemoteSessions,
    /// Daemon-hosted interactive PTY terminals.
    pub terminals: crate::terminals::TerminalManager,
    pub sessions: Arc<SessionManager>,
    pub automations: Arc<AutomationEngine>,
    pub presets: Arc<Presets>,
    pub pr_status: Arc<crate::prs::PrStatusCache>,
    pub squad_prs: crate::squad_prs::SquadPrsCache,
    pub pr_marks: crate::pr_marks::PrMarks,
    pub pr_attention: crate::pr_attention::PrAttention,
    pub pr_comment_state: crate::pr_comment_state::PrCommentState,
    pub pr_drafts: crate::pr_drafts::PrDrafts,
    pub pr_viewed: crate::pr_viewed::PrViewed,
    pub pr_fix_trackings: Arc<crate::pr_fix_tracking::PrFixTrackings>,
    pub github_rate_limit: crate::github_rate_limit::RateLimitCache,
    pub dispatcher: Arc<crate::dispatcher::Dispatcher>,
    pub started_at: String,
    pub started_ms: i64,
    pub hook_token: String,
    pub state_dir: PathBuf,
    pub vault_root: PathBuf,
    pub skill_root: Option<PathBuf>,
    pub ui_token: String,
    pub require_loopback_token: bool,
    pub read_only: bool,
    pub model_update_in_flight: Arc<std::sync::atomic::AtomicBool>,
    pub max_body_bytes: usize,
    /// Exact `Origin` values allowed to send mutating requests and to receive CORS headers
    /// (`AIDP_ALLOWED_ORIGINS`, comma-separated), plus the daemon's own loopback origins for
    /// its listening port, added at startup. Any other explicit Origin is refused.
    pub allowed_origins: Vec<String>,
    /// Single-use tokens minted by `POST /api/events/token` for `EventSource`, which cannot
    /// send headers. Consumed on first use, valid [`SSE_TOKEN_TTL`].
    pub sse_tokens: Mutex<HashMap<String, Instant>>,
    /// Directories served by `GET /api/local-view/:token/*path`.
    pub local_views: crate::models::local_views::LocalViews,
    /// Request threads currently running, SSE connections included.
    pub inflight_requests: Arc<AtomicUsize>,
    /// Ceiling on [`App::inflight_requests`]; beyond it a request gets `503`.
    pub max_inflight_requests: usize,
    /// SSE streams currently open, capped by `gateway.max_open_streams`; they hold no request slot.
    pub open_streams: Arc<AtomicUsize>,
    /// The ticket flow engine; `None` when no vault is configured.
    pub flows: Option<Arc<crate::flows::FlowEngine>>,
    /// Executor of native runs served under `/api/runs`.
    pub native_runs: Arc<crate::native_runs::NativeRunManager>,
    /// Chooses between a native run and a legacy session for every template launch.
    pub launcher: Arc<crate::launcher::RunLauncher>,
    /// Shared memory store, background re-index and run-end ingestion.
    pub memory: Arc<crate::memory_ingest::MemoryHub>,
    /// Web UI build answering the non-API reads (`--ui-dir`); empty serves none.
    pub static_ui: crate::static_ui::StaticUi,
    /// The pipeline doctor; `None` without a flow engine.
    pub doctor: Option<Arc<crate::doctor::Doctor>>,
    /// Stale-while-revalidate caches of the worktree and memory listings.
    pub route_caches: crate::route_caches::RouteCaches,
    /// Feeds the stop channel the Ctrl-C handler and `POST /api/gateway/shutdown` share.
    pub stop_requests: Sender<()>,
    /// Set by the first stop request, so a repeated one is answered as already stopping.
    pub stopping: AtomicBool,
    /// Release check, package download and install request of the suite.
    pub updater: Arc<crate::update::Updater>,
}

impl App {
    /// Asks `serve()` to run its ordered stop; returns whether a stop was already requested.
    pub fn request_stop(&self) -> bool {
        let already = self.stopping.swap(true, Ordering::SeqCst);
        if !already {
            let _ = self.stop_requests.send(());
        }
        already
    }
}

/// Whether a peer may call `POST /api/gateway/shutdown`: loopback addresses only.
pub fn shutdown_peer_allowed(peer: Option<std::net::IpAddr>) -> bool {
    peer.is_some_and(|ip| ip.is_loopback())
}

/// The JSON answer of a launch: a native run acknowledgement, or the session launch unchanged.
fn launched_reply(launched: crate::models::launched_run::LaunchedRun) -> Reply {
    use crate::models::enums::engine::Engine;
    use crate::models::launched_run::LaunchedRun;
    use crate::models::native_launch_accepted::NativeLaunchAccepted;
    match launched {
        LaunchedRun::Session(launch) => Reply::Json(STATUS_OK, launch.to_json()),
        LaunchedRun::Native { run_id } => {
            let accepted = NativeLaunchAccepted {
                ok: true,
                run_id,
                mode: Engine::Native,
            };
            Reply::Json(
                STATUS_OK,
                serde_json::to_value(accepted).unwrap_or_default(),
            )
        }
    }
}

/// Ceiling on concurrently running refusal threads; past it a body-carrying refusal runs inline.
const MAX_REFUSAL_THREADS: usize = 64;

/// Name of a thread answering `503` to a saturated request that may carry an unread body.
const REFUSAL_THREAD_NAME: &str = "aidp-refuse-saturated";

/// Name of the thread refusing, in turn, the body-carrying requests past [`MAX_REFUSAL_THREADS`].
const OVERFLOW_REFUSAL_THREAD_NAME: &str = "aidp-refuse-overflow";

/// Request header announcing a chunked body.
const HEADER_TRANSFER_ENCODING: &str = "Transfer-Encoding";

/// Default ceiling on concurrently running request threads (override:
/// `AIDP_MAX_INFLIGHT_REQUESTS`, see [`parse_max_inflight_requests`]).
pub const MAX_INFLIGHT_REQUESTS: usize = 256;

/// Error message of the `503` answered when every request slot is taken.
pub const TOO_MANY_REQUESTS_MESSAGE: &str = "too many requests in flight";

/// Error message of the `503` answered when every stream slot is taken.
pub const TOO_MANY_STREAMS_MESSAGE: &str = "too many open streams";

/// HTTP status answered when every request slot is taken.
const SERVICE_UNAVAILABLE: u16 = 503;

/// Environment variable overriding [`MAX_INFLIGHT_REQUESTS`].
const MAX_INFLIGHT_REQUESTS_ENV: &str = "AIDP_MAX_INFLIGHT_REQUESTS";

/// Frames an SSE stream buffers before its forwarder waits; exceeds the
/// connect frame plus the 100-event replay, so a replay never waits.
pub const SSE_CHANNEL_CAPACITY: usize = 256;

/// Pause between two attempts to push a frame into a full SSE channel.
const SSE_RETRY_INTERVAL: Duration = Duration::from_millis(50);

/// How long an SSE channel may stay full before the client counts as stalled.
const SSE_STALL_GRACE: Duration = Duration::from_secs(5);

/// Bus event type emitted once when an SSE stream is closed for stalling.
pub const SSE_OVERFLOW_EVENT: &str = "overflow";

/// Keep-alive ping interval of an SSE stream while the open-stream count is below the pressure mark.
const SSE_PING_INTERVAL: Duration = Duration::from_secs(25);

/// Keep-alive ping interval once the open-stream count reaches the pressure mark, so a closed
/// peer frees its slot quickly.
const SSE_PING_INTERVAL_PRESSURED: Duration = Duration::from_secs(2);

/// How often an idle SSE forwarder re-evaluates whether a ping is due.
const SSE_PING_POLL: Duration = Duration::from_millis(500);

/// Numerator and denominator of the open-stream fraction of the budget that switches to the
/// pressured ping interval.
const SSE_PRESSURE_FRACTION: (usize, usize) = (3, 4);

/// Ping interval for `open` streams against a budget of `max`: pressured at or above 3/4 of it.
pub fn stream_ping_interval(open: usize, max: usize) -> Duration {
    let (num, den) = SSE_PRESSURE_FRACTION;
    if open.saturating_mul(den) >= max.saturating_mul(num) {
        SSE_PING_INTERVAL_PRESSURED
    } else {
        SSE_PING_INTERVAL
    }
}

/// True when `idle` has outlasted the ping interval that the current stream pressure selects.
fn ping_due(app: &App, idle: Duration) -> bool {
    let max = aidp_core::settings::current().gateway.max_open_streams();
    idle >= stream_ping_interval(app.open_streams.load(Ordering::SeqCst), max)
}

/// How often `serve()` checks for a stop signal or a finished accept thread.
const SIGNAL_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Pure half of the `AIDP_MAX_INFLIGHT_REQUESTS` override: an absent, empty,
/// non-numeric, zero or negative value falls back to [`MAX_INFLIGHT_REQUESTS`].
pub fn parse_max_inflight_requests(raw: Option<&str>) -> usize {
    raw.and_then(parse_positive_byte_count)
        .unwrap_or(MAX_INFLIGHT_REQUESTS)
}

/// [`parse_max_inflight_requests`] over the process environment, read once in `serve_on()`.
fn max_inflight_requests_from_env() -> usize {
    parse_max_inflight_requests(std::env::var(MAX_INFLIGHT_REQUESTS_ENV).ok().as_deref())
}

/// One taken request slot; dropping it, panic included, releases the slot.
struct InflightSlot {
    counter: Arc<AtomicUsize>,
}

impl InflightSlot {
    fn acquire(counter: &Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        InflightSlot {
            counter: Arc::clone(counter),
        }
    }
}

impl Drop for InflightSlot {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

/// One open stream slot; dropping it, panic included, releases the slot.
struct StreamSlot {
    counter: Arc<AtomicUsize>,
}

impl StreamSlot {
    fn try_acquire(counter: &Arc<AtomicUsize>, max: usize) -> Option<Self> {
        let previous = counter.fetch_add(1, Ordering::SeqCst);
        let slot = StreamSlot {
            counter: Arc::clone(counter),
        };
        (previous < max).then_some(slot)
    }
}

impl Drop for StreamSlot {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

/// True when dropping `request` after its reply would read an announced body from the socket.
fn may_carry_unread_body(request: &Request) -> bool {
    match request.body_length() {
        Some(len) => len > 0,
        None => request
            .headers()
            .iter()
            .any(|h| h.field.equiv(HEADER_TRANSFER_ENCODING)),
    }
}

/// Starts the thread that refuses, one after another, the body-carrying requests past the bound.
fn spawn_overflow_refuser() -> Sender<Request> {
    let (sender, receiver) = channel::<Request>();
    let spawned = thread::Builder::new()
        .name(OVERFLOW_REFUSAL_THREAD_NAME.to_string())
        .spawn(move || receiver.into_iter().for_each(refuse_saturated));
    if let Err(error) = spawned {
        warn!(%error, "overflow refusal thread not started");
    }
    sender
}

/// Refuses on the accept thread; a request that may carry an unread body goes to a bounded
/// refusal thread, since dropping it drains the body. At the bound it waits for the overflow thread.
fn refuse_from_accept_thread(
    request: Request,
    refusals: &Arc<AtomicUsize>,
    overflow: &Sender<Request>,
) {
    if !may_carry_unread_body(&request) {
        refuse_saturated(request);
        return;
    }
    let previous = refusals.fetch_add(1, Ordering::SeqCst);
    let guard = InflightSlot {
        counter: Arc::clone(refusals),
    };
    if previous >= MAX_REFUSAL_THREADS {
        drop(guard);
        if let Err(SendError(request)) = overflow.send(request) {
            refuse_saturated(request);
        }
        return;
    }
    let slot = Arc::new(Mutex::new(Some((request, guard))));
    let thread_slot = Arc::clone(&slot);
    let spawned = thread::Builder::new()
        .name(REFUSAL_THREAD_NAME.to_string())
        .spawn(move || {
            let taken = thread_slot.lock().ok().and_then(|mut g| g.take());
            if let Some((request, _guard)) = taken {
                refuse_saturated(request);
            }
        });
    if spawned.is_err() {
        let taken = slot.lock().ok().and_then(|mut g| g.take());
        if let Some((request, _guard)) = taken {
            if let Err(SendError(request)) = overflow.send(request) {
                refuse_saturated(request);
            }
        }
    }
}

/// Answers `503` without spawning a request thread, when every slot is taken.
fn refuse_saturated(request: Request) {
    refuse_unavailable(request, TOO_MANY_REQUESTS_MESSAGE);
}

/// Answers `503` with `message` as the error.
fn refuse_unavailable(request: Request, message: &str) {
    let logged_path = loggable_path(request.url());
    warn!(method = %request.method(), path = %logged_path, status = SERVICE_UNAVAILABLE, "request refused: {message}");
    let body = json!({ "error": message }).to_string();
    let mut response =
        Response::from_string(body).with_status_code(StatusCode(SERVICE_UNAVAILABLE));
    response.add_header(hdr(HEADER_CONTENT_TYPE, CONTENT_TYPE_JSON));
    let _ = request.respond(response);
}

/// Host name of this machine, trusted for the loopback token exemption.
const HOST_LOCALHOST: &str = "localhost";

const HEADER_HOST: &str = "Host";

/// Lifetime of an ephemeral SSE token.
const SSE_TOKEN_TTL: Duration = Duration::from_secs(30);

/// Largest request body read, in bytes; above it the request is answered `413`.
/// Override with `AIDP_MAX_BODY_BYTES`, see [`parse_max_body_bytes`].
pub const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;

/// The body limit of one route: file-carrying routes fit the largest upload, unless lowered.
pub fn route_body_limit(method: &Method, segments: &[&str], configured: usize) -> usize {
    let carries_files = *method == Method::Post
        && matches!(
            segments,
            ["sessions"] | ["sessions", _, "resume" | "files" | "reply"]
        );
    if carries_files && configured >= MAX_BODY_BYTES {
        configured.max(MAX_UPLOAD_BODY_BYTES)
    } else {
        configured
    }
}

fn parse_positive_byte_count(raw: &str) -> Option<usize> {
    raw.trim().parse::<usize>().ok().filter(|&n| n > 0)
}

/// Pure half of the `AIDP_MAX_BODY_BYTES` override: an invalid or zero value
/// falls back to [`MAX_BODY_BYTES`] rather than disabling the bound.
pub fn parse_max_body_bytes(raw: Option<&str>) -> usize {
    raw.and_then(parse_positive_byte_count)
        .unwrap_or(MAX_BODY_BYTES)
}

/// [`parse_max_body_bytes`] over the process environment, read in `serve_on()`.
pub fn max_body_bytes_from_env() -> usize {
    parse_max_body_bytes(std::env::var(ENV_MAX_BODY_BYTES).ok().as_deref())
}

/// Configuration for starting an HTTP gateway daemon on a pre-bound listener.
pub struct HttpConfig {
    pub state_dir: PathBuf,
    pub vault_root: PathBuf,
    pub hook_token: String,
    pub ui_token: String,
    pub read_only: bool,
    pub allowed_origins: Vec<String>,
}

/// Handle to a running gateway HTTP server, holding the bound port and references to
/// cleanly shut down the daemon.
pub struct ServeHandle {
    app: Arc<App>,
    server: Arc<Server>,
    port: u16,
    sessions: Arc<SessionManager>,
    shutdown: Arc<crate::shutdown::Shutdown>,
    stop_requests: Receiver<()>,
    accept_thread: Option<std::thread::JoinHandle<()>>,
    flows_background: Option<crate::flows::recovery::Background>,
    doctor_thread: Option<std::thread::JoinHandle<()>>,
    purge_thread: Option<std::thread::JoinHandle<()>>,
    _daemon_lock: crate::daemon_lock::DaemonLock,
}

impl ServeHandle {
    /// Shared runtime services; direct Rust callers enforce their own access policy.
    pub fn app(&self) -> &Arc<App> {
        &self.app
    }

    /// The port the listener is actually bound to (never 0), from `Server::server_addr()`.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Sender the Ctrl-C handler uses: the same channel as the shutdown route.
    pub fn stop_sender(&self) -> Sender<()> {
        self.app.stop_requests.clone()
    }

    /// Waits up to `timeout` for a stop request; true when one arrived.
    pub fn wait_stop_request(&self, timeout: Duration) -> bool {
        self.stop_requests.recv_timeout(timeout).is_ok()
    }

    /// Stops admission, owned work and background services before returning.
    pub fn stop(mut self) {
        if let Err(error) = self.try_stop() {
            tracing::error!(%error, "gateway shutdown could not confirm every owned process stopped");
        }
    }

    /// Retains the handle on failure so embedded hosts keep their ownership lock.
    pub fn try_stop(&mut self) -> anyhow::Result<()> {
        self.shutdown.set();
        self.app.remote_sessions.stop_all();
        self.app.terminals.stop_all();
        self.server.unblock();
        if let Some(t) = self.accept_thread.take() {
            let _ = t.join();
        }
        if let Some(background) = self.flows_background.take() {
            background.join();
        }
        if let Some(doctor) = self.doctor_thread.take() {
            let _ = doctor.join();
        }
        if let Some(purge) = self.purge_thread.take() {
            let _ = purge.join();
        }
        if let Some(flows) = &self.app.flows {
            flows.shutdown()?;
        }
        self.app.native_runs.try_shutdown()?;
        self.sessions.try_shutdown()?;
        self.checkpoint_databases();
        Ok(())
    }

    /// Folds the write-ahead logs of the state and memory databases into their files, so a clean
    /// stop leaves no `-wal` behind. A failure is logged: the next open folds the log anyway.
    fn checkpoint_databases(&self) {
        if let Err(error) = aidp_state::checkpoint_open_databases() {
            tracing::warn!(%error, "state database not checkpointed at shutdown");
        }
        if let Err(error) = self.app.memory.checkpoint() {
            tracing::warn!(%error, "memory database not checkpointed at shutdown");
        }
    }

    /// True once the accept thread has exited (or was already joined).
    pub fn is_finished(&self) -> bool {
        self.accept_thread
            .as_ref()
            .is_none_or(|accept_thread| accept_thread.is_finished())
    }
}

enum Reply {
    Json(u16, Value),
    Empty(u16),
    Stream(Box<dyn Read + Send + 'static>),
    Text(u16, String, &'static str),
    /// An image read from GitHub, served sandboxed so an SVG opened alone runs no script.
    Asset(aidp_integrations::models::github_asset::GithubAsset),
    /// A file of the web UI build (`--ui-dir`).
    Static(crate::models::static_file::StaticFile),
}

impl From<(u16, Value)> for Reply {
    fn from((status, body): (u16, Value)) -> Self {
        Reply::Json(status, body)
    }
}

impl From<crate::models::FlowReply> for Reply {
    fn from(reply: crate::models::FlowReply) -> Self {
        Reply::Json(reply.status, reply.body)
    }
}

impl From<crate::run_files::RunFilesReply> for Reply {
    fn from(reply: crate::run_files::RunFilesReply) -> Self {
        use crate::run_files::RunFilesReply;
        match reply {
            RunFilesReply::Json(status, value) => Reply::Json(status, value),
            RunFilesReply::File(file) => Reply::Static(file),
            RunFilesReply::Error(status, message) => err(status, message),
        }
    }
}

fn err(code: u16, msg: impl ToString) -> Reply {
    let status = ApiStatus::from_status(code);
    Reply::Json(
        code,
        json!({ "error": msg.to_string(), "code": status.code() }),
    )
}

fn ok() -> Reply {
    Reply::Json(STATUS_OK, json!({ "ok": true }))
}

/// Maps a PR route result onto its HTTP reply, keeping the machine-read `reason` of a 404.
fn pr_reply(result: Result<Value, crate::prs::PrRouteError>) -> Reply {
    match result {
        Ok(value) => Reply::Json(STATUS_OK, value),
        Err(error) => Reply::Json(error.status(), error.body()),
    }
}

/// Runs a PR page handler with the shared caches, stores and the real `gh` runner.
fn pr_detail_call<T>(
    app: &App,
    input: Result<T, String>,
    handler: impl FnOnce(&PrDetailContext<'_>, T) -> Result<Value, crate::prs::PrRouteError>,
) -> Reply {
    pr_detail_call_in(app, None, input, handler)
}

/// Like `pr_detail_call`, with the checkout the handler may read.
fn pr_detail_call_in<T>(
    app: &App,
    workspace_root: Option<&std::path::Path>,
    input: Result<T, String>,
    handler: impl FnOnce(&PrDetailContext<'_>, T) -> Result<Value, crate::prs::PrRouteError>,
) -> Reply {
    let input = match input {
        Ok(input) => input,
        Err(message) => return err(STATUS_BAD_REQUEST, message),
    };
    let runner = aidp_core::host_runner::current();
    let runner = &*runner;
    let bot_authors = aidp_integrations::squad::load_config().bot_authors;
    let ctx = PrDetailContext {
        cache: &app.pr_status,
        bus: &app.bus,
        squad: &app.squad_prs,
        drafts: &app.pr_drafts,
        viewed: &app.pr_viewed,
        runner,
        workspace_root,
        bot_authors: &bot_authors,
    };
    pr_reply(handler(&ctx, input))
}

/// Each provider's own registry rows, in the order of `providers`.
fn provider_rows(
    providers: &[Arc<dyn aidp_agents::AgentProvider>],
    state_dir: &Path,
) -> Vec<(String, Vec<aidp_agents::OwnedSession>)> {
    providers
        .iter()
        .map(|provider| {
            (
                provider.id().to_string(),
                crate::owned_sessions::rows_of(state_dir, provider.id()),
            )
        })
        .collect()
}

/// Serializes each listed session with the id of the provider that stored it.
fn tag_provider<T: serde::Serialize>(listed: Vec<(String, T)>) -> Value {
    Value::Array(
        listed
            .into_iter()
            .map(|(provider, session)| {
                let mut item = json!(session);
                item[KEY_PROVIDER] = json!(provider);
                item
            })
            .collect(),
    )
}

fn api_err(e: impl Into<ApiError>) -> Reply {
    let api_error: ApiError = e.into();
    Reply::Json(
        api_error.status.status(),
        json!({ "error": api_error.message, "code": api_error.status.code() }),
    )
}

pub fn serve_on(listener: TcpListener, config: HttpConfig) -> anyhow::Result<ServeHandle> {
    serve_on_with_auth(
        listener,
        config,
        false,
        crate::models::runtime_environment::RuntimeEnvironment {
            skill_root: skill_root(),
            ..Default::default()
        },
    )
}

/// [`serve_on`] with explicit runtime configuration, the UI directory included.
pub fn serve_on_with_environment(
    listener: TcpListener,
    config: HttpConfig,
    environment: crate::models::runtime_environment::RuntimeEnvironment,
) -> anyhow::Result<ServeHandle> {
    serve_on_with_auth(listener, config, false, environment)
}

/// Starts an embedded server requiring the UI token from loopback clients as well.
pub fn serve_on_authenticated(
    listener: TcpListener,
    config: HttpConfig,
) -> anyhow::Result<ServeHandle> {
    anyhow::ensure!(!config.ui_token.is_empty(), TOKEN_REQUIRED);
    serve_on_embedded(
        listener,
        config,
        crate::models::runtime_environment::RuntimeEnvironment {
            skill_root: skill_root(),
            ..Default::default()
        },
    )
}

/// Starts an authenticated runtime with explicit skill and child process configuration.
pub fn serve_on_embedded(
    listener: TcpListener,
    config: HttpConfig,
    environment: crate::models::runtime_environment::RuntimeEnvironment,
) -> anyhow::Result<ServeHandle> {
    anyhow::ensure!(!config.ui_token.is_empty(), TOKEN_REQUIRED);
    serve_on_with_auth(listener, config, true, environment)
}

/// Imports every legacy source into `database` before anything reads the state, so a first start
/// after an upgrade resumes the runs and flows that were in flight. Failures are logged, never fatal.
fn import_legacy_state(database: &Arc<aidp_state::StateDb>, vault_root: &Path, state_dir: &Path) {
    let started = std::time::Instant::now();
    match crate::legacy_archive::import_all(database, vault_root, state_dir) {
        Ok(failures) if failures.is_empty() => {}
        Ok(failures) => {
            for failure in &failures {
                tracing::warn!(path = %failure.path, "legacy import: {}", failure.reason);
            }
        }
        Err(error) => tracing::warn!(%error, "legacy state not fully imported"),
    }
    if let Err(error) = aidp_core::run::database_for(Some(vault_root), vault_root) {
        tracing::warn!(%error, "runs not imported");
    }
    tracing::info!("legacy import finished in {:?}", started.elapsed());
}

fn serve_on_with_auth(
    listener: TcpListener,
    config: HttpConfig,
    require_loopback_token: bool,
    environment: crate::models::runtime_environment::RuntimeEnvironment,
) -> anyhow::Result<ServeHandle> {
    aidp_core::offline::announce();
    crate::store::ensure_dir(&config.state_dir);
    let daemon_lock = crate::daemon_lock::DaemonLock::acquire(&config.state_dir)?;
    serve_locked(
        listener,
        config,
        require_loopback_token,
        environment,
        daemon_lock,
    )
}

/// [`serve_on_with_auth`] for a caller that already holds the daemon lock of the state directory.
fn serve_locked(
    listener: TcpListener,
    mut config: HttpConfig,
    require_loopback_token: bool,
    environment: crate::models::runtime_environment::RuntimeEnvironment,
    daemon_lock: crate::daemon_lock::DaemonLock,
) -> anyhow::Result<ServeHandle> {
    let static_ui = crate::static_ui::StaticUi::open(environment.ui_dir.as_deref())?;
    let mut purge_database = None;
    if !config.vault_root.as_os_str().is_empty() {
        let database = aidp_state::StateDb::shared(&aidp_state::db_path(&config.state_dir))?;
        aidp_state::bind_vault(&config.vault_root, database.clone());
        aidp_tickets::config::apply_system_settings(&config.vault_root);
        import_legacy_state(&database, &config.vault_root, &config.state_dir);
        purge_database = Some(database.clone());
        let backfill_database = database;
        std::thread::spawn(move || {
            match crate::pixellab_usage::backfill_runs(&backfill_database) {
                Ok(filled) if filled > 0 => {
                    tracing::info!("recorded the Pixellab usage of {filled} imported run(s)")
                }
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "Pixellab usage not backfilled"),
            }
        });
    }
    let shutdown = Arc::new(crate::shutdown::Shutdown::new());
    let (stop_requests, stop_receiver) = channel::<()>();

    let port = listener.local_addr()?.port();
    let bound_ip = listener.local_addr()?.ip();
    let lan_ips = if bound_ip.is_unspecified() {
        detect_lan_ips()
    } else {
        Vec::new()
    };
    add_own_origins(&mut config.allowed_origins, port, bound_ip, &lan_ips);
    let gateway_url = format!(
        "{}:{port}",
        if listener.local_addr()?.is_ipv6() {
            crate::models::constants::flow_execution::LOOPBACK_HTTP_V6
        } else {
            crate::models::constants::flow_execution::LOOPBACK_HTTP
        }
    );

    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&config.state_dir));
    let mut child_environment = environment.child_environment;
    if let Some(root) = &environment.skill_root {
        child_environment.insert(
            crate::models::constants::flow_execution::SKILL_ROOT_ENV.to_string(),
            root.to_string_lossy().to_string(),
        );
    }
    child_environment.extend(runtime_environment(&config, &gateway_url));
    let sessions = SessionManager::try_load(&config.state_dir, bus.clone(), projects.clone())?
        .with_runtime_environment(child_environment);
    let sessions = match environment.mcp_catalog {
        Some(reader) => sessions.with_mcp_catalog(reader),
        None => sessions,
    };
    for (configuration_id, configuration) in environment.initial_mcp_configurations {
        sessions
            .mcp_configurations()
            .upsert(configuration_id, configuration)?;
    }
    let model = match environment.model_loader.clone() {
        Some(loader) => {
            crate::model_service::ModelService::with_loader(&config.state_dir, bus.clone(), loader)
        }
        None => crate::model_service::ModelService::new(&config.state_dir, bus.clone()),
    };
    let native_runs = build_native_runs(&config, &sessions, &projects, &bus, &model);
    let launcher = Arc::new(crate::launcher::RunLauncher::new(
        sessions.clone(),
        native_runs.clone(),
    ));
    let automations = AutomationEngine::load(
        &config.state_dir,
        sessions.clone(),
        projects.clone(),
        bus.clone(),
    );
    automations.set_launcher(launcher.clone());
    automations.start_threads(shutdown.clone());
    crate::runs::start_watcher(sessions.clone(), bus.clone(), shutdown.clone());
    let warm_sessions = sessions.clone();
    std::thread::spawn(move || {
        for provider in warm_sessions.providers() {
            provider.list_all_external_sessions(&[]);
        }
    });
    let unity_roots: Vec<std::path::PathBuf> = projects
        .list()
        .iter()
        .map(|project| project.checkout_path().into())
        .collect();
    std::thread::spawn(move || crate::unity_inspect::warm_indexes(&unity_roots));
    let presets = Arc::new(Presets::load(&config.state_dir, bus.clone()));
    let dispatcher = crate::dispatcher::Dispatcher::new_with_launcher(
        config.vault_root.clone(),
        sessions.clone(),
        launcher.clone(),
        projects.clone(),
        bus.clone(),
    );
    dispatcher.spawn(shutdown.clone());
    let pr_status = Arc::new(crate::prs::PrStatusCache::new(Box::new(
        aidp_core::clock::SystemClock,
    )));
    let (flows, flows_background) = start_flow_engine(
        &config, &sessions, &projects, &bus, &shutdown, &pr_status, &launcher,
    )
    .unzip();
    if let Some(engine) = flows.as_ref() {
        dispatcher.attach_flows(engine.clone());
    }

    native_runs.resume_all();
    sessions.drain_resumed();
    let purge_thread = crate::purge_loop::spawn(
        purge_steps(&native_runs, &sessions, flows.as_ref(), purge_database),
        Default::default(),
        shutdown.clone(),
    );

    let squad_prs = crate::squad_prs::SquadPrsCache::persisted(
        Box::new(aidp_core::clock::SystemClock),
        Box::new(crate::squad_prs::GhSquadFetcher::new(
            projects.clone(),
            &config.state_dir,
        )),
        config
            .state_dir
            .join(crate::squad_prs::SQUAD_REPOS_CACHE_DIR)
            .join(crate::squad_prs::SQUAD_SNAPSHOT_FILE),
    );
    let pr_marks = crate::pr_marks::PrMarks::new(&config.state_dir);
    let pr_attention = crate::pr_attention::PrAttention::new(&config.state_dir);
    let pr_comment_state = crate::pr_comment_state::PrCommentState::new(&config.state_dir);
    let pr_drafts = crate::pr_drafts::PrDrafts::new(&config.state_dir);
    let pr_viewed = crate::pr_viewed::PrViewed::new(&config.state_dir);
    let pr_fix_trackings = Arc::new(crate::pr_fix_tracking::PrFixTrackings::new(
        &config.state_dir,
    ));
    let doctor = flows
        .as_ref()
        .map(|engine| build_doctor(&config, engine, &native_runs, &projects));
    let doctor_thread = doctor.as_ref().map(|doctor| doctor.spawn(shutdown.clone()));
    let memory = crate::memory_ingest::MemoryHub::with_model(
        &config.state_dir,
        &config.vault_root,
        bus.clone(),
        model,
    );
    memory.model().start_if_autostart();
    memory.spawn_listener(native_runs.clone(), projects.clone());
    memory.spawn_catch_up(projects.clone());
    memory.spawn_warm_vectors(projects.list());
    let updater = crate::update::Updater::new(
        &config.state_dir,
        Arc::new(crate::update_source::GhReleaseSource),
    );
    let app = Arc::new(App {
        remote_sessions: crate::remote_sessions::RemoteSessions::default(),
        terminals: crate::terminals::TerminalManager::default(),
        bus,
        projects,
        sessions: sessions.clone(),
        automations,
        presets,
        pr_status,
        squad_prs,
        pr_marks,
        pr_attention,
        pr_comment_state,
        pr_drafts,
        pr_viewed,
        pr_fix_trackings,
        github_rate_limit: crate::github_rate_limit::RateLimitCache::new(
            Box::new(aidp_core::clock::SystemClock),
            Box::new(crate::github_rate_limit::GhRateLimitReader),
        ),
        dispatcher,
        started_at: now_iso(),
        started_ms: now_ms(),
        hook_token: config.hook_token,
        state_dir: config.state_dir,
        vault_root: config.vault_root,
        skill_root: environment.skill_root,
        ui_token: config.ui_token,
        require_loopback_token,
        read_only: config.read_only,
        model_update_in_flight: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        max_body_bytes: max_body_bytes_from_env(),
        allowed_origins: config.allowed_origins,
        sse_tokens: Mutex::new(HashMap::new()),
        local_views: crate::models::local_views::LocalViews::default(),
        inflight_requests: Arc::new(AtomicUsize::new(0)),
        max_inflight_requests: max_inflight_requests_from_env(),
        open_streams: Arc::new(AtomicUsize::new(0)),
        flows,
        native_runs,
        launcher,
        memory,
        static_ui,
        doctor,
        route_caches: crate::route_caches::RouteCaches::default(),
        stop_requests,
        stopping: AtomicBool::new(false),
        updater,
    });
    if !app.read_only {
        crate::model_update::recover_interrupted(&app.state_dir);
        let resuming = app.clone();
        std::thread::spawn(move || crate::pr_fix::resume_stored_fixes(&resuming));
    }
    spawn_cache_invalidator(&app);
    let server =
        Arc::new(Server::from_listener(listener, None).map_err(|e| anyhow!("from_listener: {e}"))?);

    let services = Arc::clone(&app);
    let server_clone = Arc::clone(&server);
    let refusals = Arc::new(AtomicUsize::new(0));
    let overflow = spawn_overflow_refuser();
    let accept_thread = std::thread::spawn(move || {
        for request in server_clone.incoming_requests() {
            if app.inflight_requests.load(Ordering::SeqCst) >= app.max_inflight_requests {
                refuse_from_accept_thread(request, &refusals, &overflow);
                continue;
            }
            let slot = InflightSlot::acquire(&app.inflight_requests);
            let app = app.clone();
            thread::spawn(move || {
                handle(app, request, slot);
            });
        }
    });

    Ok(ServeHandle {
        app: services,
        server,
        port,
        sessions,
        shutdown,
        stop_requests: stop_receiver,
        accept_thread: Some(accept_thread),
        flows_background,
        doctor_thread,
        purge_thread: Some(purge_thread),
        _daemon_lock: daemon_lock,
    })
}

/// Drops the cached reads a bus event outdates: memory listings on a memory event, and the runs
/// of the event's ticket in the vault index on a run event.
fn spawn_cache_invalidator(app: &Arc<App>) {
    let events = app.bus.subscribe();
    let app = Arc::clone(app);
    let spawned = thread::Builder::new()
        .name(CACHE_INVALIDATOR_THREAD.to_string())
        .spawn(move || {
            while let Ok(event) = events.recv() {
                let kind = event["type"].as_str().unwrap_or_default();
                if kind.starts_with(MEMORY_EVENT_PREFIX) {
                    app.route_caches.memory.clear();
                }
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "cache invalidator not started");
    }
}

fn runtime_environment(config: &HttpConfig, gateway_url: &str) -> BTreeMap<String, String> {
    use crate::models::constants::flow_execution::{
        GATEWAY_DIR_ENV, GATEWAY_URL_ENV, UI_TOKEN_ENV, VAULT_ENV,
    };
    BTreeMap::from([
        (GATEWAY_URL_ENV.to_string(), gateway_url.to_string()),
        (
            GATEWAY_DIR_ENV.to_string(),
            config.state_dir.to_string_lossy().to_string(),
        ),
        (UI_TOKEN_ENV.to_string(), config.ui_token.clone()),
        (
            VAULT_ENV.to_string(),
            if config.vault_root.as_os_str().is_empty() {
                crate::models::constants::flow_execution::VAULT_DISABLED.to_string()
            } else {
                config.vault_root.to_string_lossy().to_string()
            },
        ),
    ])
}

/// Builds the native run executor over the daemon's own session manager.
fn build_native_runs(
    config: &HttpConfig,
    sessions: &Arc<SessionManager>,
    projects: &Arc<Projects>,
    bus: &Arc<Bus>,
    model: &Arc<crate::model_service::ModelService>,
) -> Arc<crate::native_runs::NativeRunManager> {
    let clock: Arc<dyn aidp_core::clock::Clock> = Arc::new(aidp_core::clock::SystemClock);
    let budget = Arc::new(crate::flows::registry::RateLimitGuard::new(
        sessions.clone(),
        config.vault_root.clone(),
        clock,
    ));
    crate::native_runs::NativeRunManager::new(
        crate::native_runs::NativeDeps::new(
            sessions.clone(),
            projects.clone(),
            bus.clone(),
            budget,
            Arc::new(crate::models::LocalLock::default()),
            &config.state_dir,
            sessions.configured_skill_root(),
        )
        .with_default_vault(config.vault_root.clone())
        .with_model_service(model.clone()),
    )
}

/// Builds the flow engine and starts its resident threads; `None` without a vault.
fn start_flow_engine(
    config: &HttpConfig,
    sessions: &Arc<SessionManager>,
    projects: &Arc<Projects>,
    bus: &Arc<Bus>,
    shutdown: &Arc<crate::shutdown::Shutdown>,
    pr_status: &Arc<crate::prs::PrStatusCache>,
    launcher: &Arc<crate::launcher::RunLauncher>,
) -> Option<(
    Arc<crate::flows::FlowEngine>,
    crate::flows::recovery::Background,
)> {
    use crate::flows::{executor::Ports, registry, FlowEngine, FlowEngineConfig};
    if config.vault_root.as_os_str().is_empty() {
        return None;
    }
    let clock: Arc<dyn aidp_core::clock::Clock> = Arc::new(aidp_core::clock::SystemClock);
    let ports = Ports {
        sessions: Arc::new(
            registry::ManagerSessions::new(sessions.clone(), projects.clone(), launcher.clone())
                .with_vault_root(config.vault_root.clone()),
        ),
        budget: Arc::new(registry::RateLimitGuard::new(
            sessions.clone(),
            config.vault_root.clone(),
            clock.clone(),
        )),
        lock: Arc::new(crate::flows::lock::SessionLock::new(sessions.clone())),
        bus: bus.clone(),
        clock,
        ids: Arc::new(aidp_core::id::SystemIdGen),
        runner: Arc::new(crate::flows::process_runner::FlowProcessRunner::new(
            aidp_core::host_runner::current(),
            sessions.runtime_environment(),
            sessions
                .runtime_environment()
                .get(crate::models::constants::flow_execution::AIDP_BIN_ENV)
                .cloned()
                .or_else(crate::flows::process_runner::aidp_program),
        )),
        lock_wait: crate::flows::FLOW_LOCK_WAIT,
    };
    let flow_dirs = sessions
        .configured_skill_root()
        .map(|root| vec![root.join(crate::flows::FLOW_TEMPLATES_DIR)])
        .unwrap_or_default();
    let engine = FlowEngine::new(
        config.vault_root.clone(),
        config.state_dir.clone(),
        registry::Registry::with_pr_status(
            pr_status.clone(),
            ticket_locator(
                config.vault_root.clone(),
                config.state_dir.clone(),
                projects.clone(),
            ),
        ),
        ports,
        FlowEngineConfig {
            flow_dirs,
            ..Default::default()
        },
    );
    crate::flows::recovery::resume_all(&engine);
    let background = crate::flows::recovery::spawn_background(
        &engine,
        shutdown.clone(),
        crate::flows::recovery::TICK_INTERVAL,
    );
    Some((engine, background))
}

/// The purges the resident loop runs, in order: runs, sessions, routing log, flows, archived tickets.
fn purge_steps(
    native_runs: &Arc<crate::native_runs::NativeRunManager>,
    sessions: &Arc<SessionManager>,
    flows: Option<&Arc<crate::flows::FlowEngine>>,
    database: Option<Arc<aidp_state::StateDb>>,
) -> Vec<crate::purge_loop::PurgeStep> {
    let mut steps: Vec<crate::purge_loop::PurgeStep> = Vec::new();
    let native_runs = native_runs.clone();
    steps.push(Box::new(move || native_runs.purge_old_details()));
    let sessions = sessions.clone();
    let purged_sessions = sessions.clone();
    steps.push(Box::new(move || purged_sessions.purge_old_details()));
    steps.push(Box::new(move || sessions.purge_routing_log()));
    if let Some(engine) = flows {
        let engine = engine.clone();
        steps.push(Box::new(move || engine.purge_old_details()));
    }
    if let Some(database) = database {
        steps.push(Box::new(move || {
            crate::retention::purge_archived_tickets(&database)
        }));
    }
    steps
}

/// Builds the pipeline doctor over the flow engine and the native runs. Its thread starts
/// later, outside the start path, and its first pass waits for the daemon to be up.
fn build_doctor(
    config: &HttpConfig,
    engine: &Arc<crate::flows::FlowEngine>,
    native_runs: &Arc<crate::native_runs::NativeRunManager>,
    projects: &Arc<Projects>,
) -> Arc<crate::doctor::Doctor> {
    use crate::models::constants::doctor::FIRST_TICK_DELAY;
    let vault = config.vault_root.clone();
    let settings: crate::doctor::ports::DoctorSettings =
        Arc::new(move || aidp_tickets::config::load(&vault).doctor);
    let unity_projects = projects.clone();
    let unity_engine = Arc::downgrade(engine);
    crate::doctor::Doctor::new(crate::doctor::DoctorDeps {
        engine: engine.clone(),
        runs: Arc::new(crate::doctor::ports::NativeDoctorRuns(native_runs.clone())),
        settings: settings.clone(),
        state_dir: config.state_dir.clone(),
        unity: Some(Arc::new(move |project_id: &str| {
            let project = unity_projects.get(project_id)?;
            let engine = unity_engine.upgrade();
            Some(crate::unity_routes::project_status(
                &project,
                engine.as_ref(),
            ))
        })),
        unity_modals: Arc::new(crate::doctor::ports::NoUnityModals),
        harness_repos: crate::doctor::harness_repos::resolver(
            settings,
            std::env::var_os(crate::models::constants::doctor::ENV_SOURCE_ROOT).map(PathBuf::from),
            skill_root(),
        ),
        first_delay: FIRST_TICK_DELAY,
    })
}

/// Resolves a ticket key to its ticket and the directory of its registered project.
fn ticket_locator(
    vault_root: PathBuf,
    state_dir: PathBuf,
    projects: Arc<Projects>,
) -> crate::models::TicketLocator {
    let flows = crate::flows::store::FlowStore::new(vault_root.clone(), state_dir);
    Arc::new(move |key| {
        let local = TicketStore::open(&vault_root)
            .ok()
            .and_then(|store| store.get(key).ok())
            .map(|(ticket, _, _)| ticket);
        let state = flows
            .index_get(key)
            .and_then(|entry| flows.load_state(&entry.repo, key));
        let ticket = local.or_else(|| {
            state
                .as_ref()
                .and_then(crate::flows::ticket_snapshot::ticket)
        })?;
        let project_name = state
            .as_ref()
            .and_then(|state| crate::flows::ticket_snapshot::project_name(&state.ticket))
            .unwrap_or(&ticket.service);
        let project = projects.get(project_name)?;
        Some((ticket, PathBuf::from(project.path)))
    })
}

/// Builds the listen address from a parsed IP, so an IPv6 host needs no bracket handling.
pub(crate) fn socket_addr(bind: IpAddr, port: u16) -> SocketAddr {
    SocketAddr::new(bind, port)
}

pub fn serve(
    bind: IpAddr,
    port: u16,
    state_dir_opt: Option<PathBuf>,
    ui_dir: Option<PathBuf>,
) -> anyhow::Result<()> {
    let dir = match state_dir_opt {
        Some(dir) => {
            if let Some(warning) =
                crate::paths::state_dir_mismatch_warning(&dir, state_dir().ok().as_deref())
            {
                warn!("{warning}");
            }
            dir
        }
        None => state_dir()?,
    };
    crate::store::ensure_dir(&dir);
    let daemon_lock = crate::daemon_lock::DaemonLock::acquire(&dir)?;
    let hook_token = std::env::var(ENV_HOOK_TOKEN).unwrap_or_default();
    if hook_token.is_empty() {
        warn!("AIDP_HOOK_TOKEN not set — inbound webhooks (/api/hooks/:id) are disabled");
    }
    let ui_token = std::env::var(ENV_UI_TOKEN).unwrap_or_default();
    check_lan_bind_token(bind, &ui_token)?;
    if ui_token.is_empty() {
        warn!("AIDP_UI_TOKEN not set — off-loopback callers get 401 on every route");
    }
    let read_only = READ_ONLY_TRUE_VALUES.contains(
        &std::env::var(ENV_READ_ONLY)
            .unwrap_or_default()
            .to_lowercase()
            .as_str(),
    );
    if read_only {
        info!("AIDP_READ_ONLY — POST/PUT/PATCH/DELETE refused outside /api/hooks");
    }
    if let Ok(raw) = std::env::var(ENV_MAX_BODY_BYTES) {
        match parse_positive_byte_count(&raw) {
            Some(n) => info!(
                "AIDP_MAX_BODY_BYTES={n} — request bodies above {n} bytes are refused with 413"
            ),
            None => warn!(
                "AIDP_MAX_BODY_BYTES={raw:?} is not a positive byte count — using the default {MAX_BODY_BYTES}"
            ),
        }
    }
    log_max_inflight_requests_override();
    let mut allowed_origins =
        parse_allowed_origins(&std::env::var(ENV_ALLOWED_ORIGINS).unwrap_or_default());
    if allowed_origins.is_empty() {
        allowed_origins =
            crate::general_settings::allowed_origins(&crate::general_settings::stored());
    }
    if allowed_origins.is_empty() {
        info!(
            "AIDP_ALLOWED_ORIGINS not set — only the daemon's own origins (loopback, plus the LAN address when bound off-loopback; port {port}) may send mutating requests with an Origin; set it to also allow a dev server such as http://127.0.0.1:5173"
        );
    }
    let vault_root = aidp_core::vault::resolve_global()
        .map(|vault| vault.root)
        .unwrap_or_default();
    let config = HttpConfig {
        state_dir: dir.clone(),
        vault_root,
        hook_token,
        ui_token,
        read_only,
        allowed_origins,
    };
    let addr = socket_addr(bind, port);
    let listener = TcpListener::bind(addr).map_err(|e| anyhow!("cannot bind {addr}: {e}"))?;
    info!(addr = %addr, state = %dir.display(), "gateway listening");
    let environment = crate::models::runtime_environment::RuntimeEnvironment {
        skill_root: skill_root(),
        ui_dir: crate::static_ui::ui_dir_or_env(ui_dir),
        mcp_catalog: Some(Arc::new(crate::mcp_hub_catalog::usable)),
        ..Default::default()
    };
    let handle = serve_locked(listener, config, false, environment, daemon_lock)?;
    crate::ci_tests::spawn_watcher(handle.app.bus.clone());
    let stop_tx = handle.stop_sender();
    if let Err(e) = ctrlc::set_handler(move || {
        let _ = stop_tx.send(());
    }) {
        error!("cannot install the Ctrl-C handler: {e}");
    }
    wait_for_stop(&handle);
    info!("stop requested — shutting down");
    handle.stop();
    Ok(())
}

/// Blocks until a stop signal arrives or the accept thread exits. A lost signal
/// channel (no Ctrl-C handler) never stops the daemon: it keeps polling the thread.
fn wait_for_stop(handle: &ServeHandle) {
    while !handle.is_finished() {
        if handle.wait_stop_request(SIGNAL_POLL_INTERVAL) {
            return;
        }
    }
}

/// Logs a valid `AIDP_MAX_INFLIGHT_REQUESTS` override, or the fallback for an invalid one.
fn log_max_inflight_requests_override() {
    let Ok(raw) = std::env::var(MAX_INFLIGHT_REQUESTS_ENV) else {
        return;
    };
    match parse_positive_byte_count(&raw) {
        Some(n) => info!(
            "{MAX_INFLIGHT_REQUESTS_ENV}={n} — requests beyond {n} in flight are refused with 503"
        ),
        None => warn!(
            "{MAX_INFLIGHT_REQUESTS_ENV}={raw:?} is not a positive count — using the default {MAX_INFLIGHT_REQUESTS}"
        ),
    }
}

/// The daemon's own origins for the port it really listens on: the three loopback names, the
/// bound address when it is a specific non-loopback one, and `detected` (the machine's LAN
/// addresses) when it listens on `0.0.0.0` / `::`. A UI served by the daemon itself sends one
/// of these on its `POST`s. No wildcard, no `null`, no other port.
fn own_origins(port: u16, bound: IpAddr, detected: &[IpAddr]) -> Vec<String> {
    let mut origins = vec![
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
        format!("http://[::1]:{port}"),
    ];
    let lan: Vec<IpAddr> = if bound.is_unspecified() {
        detected.to_vec()
    } else {
        vec![bound]
    };
    for ip in lan {
        if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
            continue;
        }
        origins.push(match ip {
            IpAddr::V4(v4) => format!("http://{v4}:{port}"),
            IpAddr::V6(v6) => format!("http://[{v6}]:{port}"),
        });
    }
    origins
}

/// Adds the daemon's own origins to the configured list, without duplicates.
fn add_own_origins(allowed: &mut Vec<String>, port: u16, bound: IpAddr, detected: &[IpAddr]) {
    for origin in own_origins(port, bound, detected) {
        if !allowed.contains(&origin) {
            allowed.push(origin);
        }
    }
}

/// Local addresses used to reach the LAN: the source address the OS picks for an outbound
/// IPv4 and IPv6 route (a connected UDP socket, nothing is sent). Other interfaces are
/// covered by `AIDP_ALLOWED_ORIGINS`.
fn detect_lan_ips() -> Vec<IpAddr> {
    let probes: [(&str, &str); 2] = [("0.0.0.0:0", "192.0.2.1:9"), ("[::]:0", "[2001:db8::1]:9")];
    probes
        .iter()
        .filter_map(|(local, remote)| {
            let socket = std::net::UdpSocket::bind(local).ok()?;
            socket.connect(remote).ok()?;
            socket.local_addr().ok().map(|a| a.ip())
        })
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified())
        .collect()
}

/// Refuses a non-loopback bind unless `AIDP_UI_TOKEN` is at least [`MIN_LAN_TOKEN_LEN`] long.
fn check_lan_bind_token(bind: IpAddr, token: &str) -> anyhow::Result<()> {
    if !bind.is_loopback() && token.chars().count() < MIN_LAN_TOKEN_LEN {
        anyhow::bail!(
            "refusing to listen on {bind}: a non-loopback --bind needs AIDP_UI_TOKEN of at least {MIN_LAN_TOKEN_LEN} characters (it is {} now)",
            token.chars().count()
        );
    }
    Ok(())
}

/// `AIDP_ALLOWED_ORIGINS` split on `,`, trimmed, empties dropped.
fn parse_allowed_origins(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .map(str::to_string)
        .collect()
}

fn hdr(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect(INVALID_HEADER_MESSAGE)
}

fn header_value(req: &Request, name: &str) -> String {
    req.headers()
        .iter()
        .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
        .map(|h| h.value.as_str().to_string())
        .unwrap_or_default()
}

/// Methods whose body carries a JSON payload the route handlers need to read.
fn method_has_body(m: &Method) -> bool {
    matches!(m, Method::Post | Method::Put | Method::Patch)
}

/// Kept in one place so the CORS preflight advertises exactly the methods `route()` accepts.
const CORS_METHODS: &str = "GET, POST, PUT, PATCH, DELETE, OPTIONS";

/// Methods that change state. One definition shared by read-only mode and the Origin check
/// so the two notions cannot diverge.
fn is_mutating(m: &Method) -> bool {
    matches!(
        m,
        Method::Post | Method::Put | Method::Patch | Method::Delete
    )
}

/// The request's `Origin` header (empty when absent) and the allowlist it is checked against.
#[derive(Clone, Copy)]
struct OriginCheck<'a> {
    origin: &'a str,
    allowed: &'a [String],
}

impl OriginCheck<'_> {
    fn is_allowed(&self) -> bool {
        !self.origin.is_empty() && self.allowed.iter().any(|o| o == self.origin)
    }
}

/// The central auth and read-only decision, a pure function. Order: OPTIONS, `/hooks`
/// exemption, read-only, Origin check, then loopback or token.
#[derive(Debug, PartialEq)]
enum Gate {
    Allow,
    Unauthorized,
    ReadOnly,
    ForbiddenOrigin,
}

/// Routes that mutate nothing and stay open on a read-only daemon: the embed and the routing preview.
fn is_read_only_exempt(segs: &[&str]) -> bool {
    use crate::models::constants::provider_settings::{SEGMENT_PROVIDERS, SEGMENT_ROUTE_PREVIEW};
    use crate::models::constants::settings::SETTINGS_SEGMENT;
    segs == [crate::models::constants::model_service::SEGMENT_EMBED]
        || segs == [SETTINGS_SEGMENT, SEGMENT_PROVIDERS, SEGMENT_ROUTE_PREVIEW]
}

#[allow(clippy::too_many_arguments)]
fn gate(
    origin: OriginCheck<'_>,
    is_loopback: bool,
    ui_token: &str,
    given: &str,
    read_only: bool,
    m: &Method,
    segs: &[&str],
) -> Gate {
    if *m == Method::Options {
        return Gate::Allow;
    }
    if segs.first() == Some(&SEGMENT_HOOKS) {
        return Gate::Allow;
    }
    if read_only && is_mutating(m) && !is_read_only_exempt(segs) {
        return Gate::ReadOnly;
    }
    if is_mutating(m) && !origin.origin.is_empty() && !origin.is_allowed() {
        return Gate::ForbiddenOrigin;
    }
    if !is_loopback && (ui_token.is_empty() || !ct_eq(given, ui_token)) {
        return Gate::Unauthorized;
    }
    Gate::Allow
}

/// Whether a body of `declared_len` bytes may be read; `None` is accepted as it is also
/// the chunked case, where the `take()` in `read_body()` stays the reference bound.
#[derive(Debug, PartialEq)]
enum BodyBound {
    Accept,
    TooLarge,
}

fn bound_body(declared_len: Option<usize>, max: usize) -> BodyBound {
    match declared_len {
        Some(n) if n > max => BodyBound::TooLarge,
        _ => BodyBound::Accept,
    }
}

/// Reads what is left of the body through a fixed buffer, required before every respond:
/// dropping an unread request allocates the size the client announced.
fn drain_body(req: &mut Request) {
    let _ = std::io::copy(req.as_reader(), &mut std::io::sink());
}

/// Hostname of a `Host` header value or an origin: scheme, port and IPv6 brackets removed.
fn hostname_of(value: &str) -> &str {
    let rest = value.split_once("://").map_or(value, |(_, r)| r);
    let authority = rest.split('/').next().unwrap_or(rest);
    match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(v6),
        None => authority.split(':').next().unwrap_or(authority),
    }
}

/// Whether a loopback peer may skip the token: its `Host` names this machine or an allowed
/// origin, which a DNS-rebound page cannot forge. A missing `Host` is not exempt.
fn loopback_host_trusted(host_header: &str, allowed: &[String]) -> bool {
    let host = hostname_of(host_header.trim());
    if host.is_empty() {
        return false;
    }
    host.eq_ignore_ascii_case(HOST_LOCALHOST)
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
        || allowed
            .iter()
            .any(|o| hostname_of(o).eq_ignore_ascii_case(host))
}

fn too_large(max: usize) -> Reply {
    err(
        STATUS_TOO_LARGE,
        format!("request body too large: limit is {max} bytes"),
    )
}

/// The JSON body of an allowed request, or the reply refusing it. An empty body is `{}`;
/// a non-empty unparsable one is a `400`.
fn read_body(req: &mut Request, method: &Method, max: usize) -> Result<(Value, Vec<u8>), Reply> {
    if bound_body(req.body_length(), max) == BodyBound::TooLarge {
        return Err(too_large(max));
    }
    let capacity = req
        .body_length()
        .map(|n| n.min(max))
        .unwrap_or(DEFAULT_BODY_CAPACITY);
    let mut buf = Vec::with_capacity(capacity);
    let _ = req
        .as_reader()
        .take((max as u64).saturating_add(1))
        .read_to_end(&mut buf);
    if bound_body(Some(buf.len()), max) == BodyBound::TooLarge {
        return Err(too_large(max));
    }
    if !method_has_body(method) {
        return Ok((json!({}), buf));
    }
    let Ok(text) = std::str::from_utf8(&buf) else {
        return Err(err(STATUS_BAD_REQUEST, INVALID_JSON_MESSAGE));
    };
    if text.trim().is_empty() {
        return Ok((json!({}), buf));
    }
    let v =
        serde_json::from_str(text).map_err(|_| err(STATUS_BAD_REQUEST, INVALID_JSON_MESSAGE))?;
    Ok((v, buf))
}

/// Consume an SSE token: true when it existed and was still fresh. Always single use.
fn consume_sse_token(app: &App, t: &str) -> bool {
    let mut m = crate::sync::lock(&app.sse_tokens);
    m.retain(|_, at| at.elapsed() <= SSE_TOKEN_TTL);
    m.remove(t).is_some()
}

/// Request credentials handed to `route()`: the header tokens, GitHub's signature header,
/// and the raw body bytes the signature is computed over.
struct ReqAuth<'a> {
    auth: &'a str,
    xtoken: &'a str,
    hub_sig: &'a str,
    github_event: &'a str,
    raw_body: &'a [u8],
    /// `Accept-Encoding`, for the precompressed files of the web UI.
    accept_encoding: &'a str,
    /// The address of the peer, `None` when the transport gives none or a loopback peer's `Host` is not this machine's.
    peer: Option<std::net::IpAddr>,
}

impl ReqAuth<'_> {
    /// The bearer token: `Authorization: Bearer`, else `X-Aidp-Token`. Never the query string.
    fn bearer(&self) -> String {
        self.auth
            .strip_prefix(BEARER_PREFIX)
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.xtoken.to_string())
    }
}

fn handle(app: Arc<App>, mut req: Request, slot: InflightSlot) {
    let started = Instant::now();
    let method = req.method().clone();
    let url = req.url().to_string();
    let logged_path = loggable_path(&url);
    let span = info_span!(
        "request",
        method = %method,
        path = %logged_path,
    );
    let _entered = span.enter();
    let (path, query) = match url.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (url.clone(), String::new()),
    };
    let auth = header_value(&req, HEADER_AUTHORIZATION);
    let xtoken = header_value(&req, HEADER_AIDP_TOKEN);
    let origin_hdr = header_value(&req, HEADER_ORIGIN);
    let hub_sig = header_value(&req, HEADER_HUB_SIGNATURE);
    let github_event = header_value(&req, HEADER_GITHUB_EVENT);
    let accept_encoding = header_value(
        &req,
        crate::models::constants::static_ui::HEADER_ACCEPT_ENCODING,
    );
    let origin = OriginCheck {
        origin: &origin_hdr,
        allowed: &app.allowed_origins,
    };
    let origin_allowed = origin.is_allowed();

    let host_hdr = header_value(&req, HEADER_HOST);
    let is_loopback = req
        .remote_addr()
        .map(|a| a.ip().is_loopback() && !app.require_loopback_token)
        .unwrap_or(false)
        && loopback_host_trusted(&host_hdr, &app.allowed_origins);
    let p_for_gate = path.trim_start_matches("/api").trim_matches('/');
    let segs_for_gate: Vec<&str> = if p_for_gate.is_empty() {
        vec![]
    } else {
        p_for_gate.split('/').collect()
    };
    let query_for_gate = parse_query(&query);
    let mut given = auth
        .strip_prefix(BEARER_PREFIX)
        .map(|s| s.to_string())
        .unwrap_or_else(|| xtoken.to_string());
    let mut es_invalid = false;
    if method == Method::Get && segs_for_gate.as_slice() == [SEGMENT_EVENTS] {
        if let Some(es) = query_for_gate.get(QUERY_ES).filter(|v| !v.is_empty()) {
            if consume_sse_token(&app, es) {
                given = app.ui_token.clone();
            } else {
                es_invalid = !is_loopback;
            }
        }
    }

    let confidential_configuration = segs_for_gate.as_slice()
        == [
            crate::models::constants::mcp_configuration::RUNTIME_SEGMENT,
            crate::models::constants::mcp_configuration::CONFIGURATIONS_SEGMENT,
        ];
    // The UI build holds no data: it is served without a token, off-loopback too. Every
    // `/api/*` route keeps the gate below.
    let static_public = matches!(method, Method::Get | Method::Head)
        && app.static_ui.root().is_some()
        && !crate::static_ui::is_api_path(&path);
    let local_view_public = crate::local_view::is_view_get(&method, &path);
    let decision = if static_public || local_view_public {
        Gate::Allow
    } else if es_invalid
        || (confidential_configuration
            && (app.ui_token.is_empty() || !ct_eq(&given, &app.ui_token)))
    {
        Gate::Unauthorized
    } else {
        gate(
            origin,
            is_loopback,
            &app.ui_token,
            &given,
            app.read_only,
            &method,
            &segs_for_gate,
        )
    };
    let mut stop_after_reply = false;
    let reply = match decision {
        Gate::ForbiddenOrigin => {
            drain_body(&mut req);
            err(STATUS_FORBIDDEN, FORBIDDEN_ORIGIN_MESSAGE)
        }
        Gate::Unauthorized => {
            drain_body(&mut req);
            err(STATUS_UNAUTHORIZED, UNAUTHORIZED_MESSAGE)
        }
        Gate::ReadOnly => {
            drain_body(&mut req);
            err(STATUS_FORBIDDEN, READ_ONLY_MESSAGE)
        }
        Gate::Allow if is_shutdown_route(&method, &segs_for_gate) => {
            drain_body(&mut req);
            if shutdown_peer_allowed(req.remote_addr().map(|peer| peer.ip())) {
                stop_after_reply = true;
                let already_stopping = app.stopping.load(Ordering::SeqCst);
                Reply::Json(
                    crate::models::constants::gateway_stop::STATUS_ACCEPTED,
                    serde_json::to_value(
                        crate::models::gateway_stop_accepted::GatewayStopAccepted {
                            stopping: true,
                            already_stopping,
                        },
                    )
                    .unwrap_or_default(),
                )
            } else {
                err(
                    STATUS_FORBIDDEN,
                    crate::models::constants::gateway_stop::NOT_LOOPBACK_MESSAGE,
                )
            }
        }
        Gate::Allow => {
            let limit = route_body_limit(&method, &segs_for_gate, app.max_body_bytes);
            let body = read_body(&mut req, &method, limit);
            drain_body(&mut req);
            match body {
                Err(r) => r,
                Ok((body_json, raw)) => {
                    let creds = ReqAuth {
                        auth: &auth,
                        xtoken: &xtoken,
                        hub_sig: &hub_sig,
                        github_event: &github_event,
                        raw_body: &raw,
                        accept_encoding: &accept_encoding,
                        peer: req.remote_addr().map(|peer| peer.ip()).filter(|ip| {
                            !ip.is_loopback()
                                || loopback_host_trusted(&host_hdr, &app.allowed_origins)
                        }),
                    };
                    match route(&app, &method, &path, &query, body_json, &creds) {
                        Ok(r) => r,
                        Err(e) => api_err(e),
                    }
                }
            }
        }
    };
    record_access(&reply, started, &method, &path);
    let mut cors: Vec<Header> = Vec::new();
    if origin_allowed {
        cors.push(hdr(HEADER_ALLOW_ORIGIN, &origin_hdr));
        cors.push(hdr(HEADER_VARY, HEADER_ORIGIN));
    }
    if origin_hdr.is_empty() || origin_allowed {
        cors.push(hdr(HEADER_ALLOW_HEADERS, CORS_ALLOWED_HEADERS));
        cors.push(hdr(HEADER_ALLOW_METHODS, CORS_METHODS));
        if method == Method::Options {
            cors.push(hdr(HEADER_ALLOW_MAX_AGE, CORS_MAX_AGE));
        }
    }
    match reply {
        Reply::Json(code, v) => {
            let (body, encoding) = crate::static_ui::encode_json(v.to_string(), &accept_encoding);
            let mut r = Response::from_data(body).with_status_code(StatusCode(code));
            r.add_header(hdr(HEADER_CONTENT_TYPE, CONTENT_TYPE_JSON));
            r.add_header(hdr(
                HEADER_VARY,
                crate::models::constants::static_ui::HEADER_ACCEPT_ENCODING,
            ));
            if let Some(encoding) = encoding {
                r.add_header(hdr(
                    crate::models::constants::static_ui::HEADER_CONTENT_ENCODING,
                    encoding.token(),
                ));
            }
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
        }
        Reply::Empty(code) => {
            let mut r = Response::empty(StatusCode(code));
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
        }
        Reply::Text(code, body, content_type) => {
            let mut r = Response::from_string(body).with_status_code(StatusCode(code));
            r.add_header(hdr(HEADER_CONTENT_TYPE, content_type));
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
        }
        Reply::Asset(asset) => {
            let mut r = Response::from_data(asset.bytes).with_status_code(StatusCode(STATUS_OK));
            r.add_header(hdr(HEADER_CONTENT_TYPE, &asset.content_type));
            r.add_header(hdr(HEADER_CACHE_CONTROL, CACHE_PRIVATE_DAY));
            r.add_header(hdr(HEADER_CONTENT_SECURITY_POLICY, CSP_SANDBOX));
            r.add_header(hdr(HEADER_CONTENT_TYPE_OPTIONS, NOSNIFF));
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
        }
        Reply::Static(file) => {
            use crate::models::constants::session_media::*;
            use crate::session_media::{parse_range, RangeSpan};
            let total = file.bytes.len() as u64;
            let span = if file.content_encoding.is_none() {
                parse_range(&header_value(&req, HEADER_RANGE), total)
            } else {
                None
            };
            let (status, bytes, content_range) = match span {
                Some(RangeSpan::Satisfiable(start, end)) => (
                    STATUS_PARTIAL_CONTENT,
                    file.bytes[start as usize..=end as usize].to_vec(),
                    Some(format!("{ACCEPT_RANGES_BYTES} {start}-{end}/{total}")),
                ),
                Some(RangeSpan::Unsatisfiable) => (
                    STATUS_RANGE_NOT_SATISFIABLE,
                    Vec::new(),
                    Some(format!("{RANGE_UNSATISFIED_PREFIX}{total}")),
                ),
                None => (STATUS_OK, file.bytes, None),
            };
            let mut r = Response::from_data(bytes).with_status_code(StatusCode(status));
            r.add_header(hdr(HEADER_ACCEPT_RANGES, ACCEPT_RANGES_BYTES));
            if let Some(value) = content_range {
                r.add_header(hdr(HEADER_CONTENT_RANGE, &value));
            }
            if let Some(value) = &file.content_disposition {
                r.add_header(hdr(HEADER_CONTENT_DISPOSITION, value));
            }
            r.add_header(hdr(HEADER_CONTENT_TYPE, file.content_type));
            r.add_header(hdr(HEADER_CACHE_CONTROL, file.cache_control));
            r.add_header(hdr(HEADER_CONTENT_TYPE_OPTIONS, NOSNIFF));
            if let Some(policy) = file.content_security_policy {
                r.add_header(hdr(HEADER_CONTENT_SECURITY_POLICY, policy));
            }
            r.add_header(hdr(
                HEADER_VARY,
                crate::models::constants::static_ui::HEADER_ACCEPT_ENCODING,
            ));
            if let Some(encoding) = file.content_encoding {
                r.add_header(hdr(
                    crate::models::constants::static_ui::HEADER_CONTENT_ENCODING,
                    encoding.token(),
                ));
            }
            for h in cors {
                r.add_header(h);
            }
            let _ = req.respond(r);
        }
        Reply::Stream(reader) => {
            let stream_ceiling = aidp_core::settings::current().gateway.max_open_streams();
            let Some(_stream_slot) = StreamSlot::try_acquire(&app.open_streams, stream_ceiling)
            else {
                drop(reader);
                drop(slot);
                refuse_unavailable(req, TOO_MANY_STREAMS_MESSAGE);
                return;
            };
            drop(slot);
            let mut headers = vec![
                hdr(HEADER_CONTENT_TYPE, CONTENT_TYPE_EVENT_STREAM),
                hdr(HEADER_CACHE_CONTROL, CACHE_NO_CACHE),
            ];
            headers.extend(cors);
            let r = Response::new(StatusCode(STATUS_OK), headers, reader, None, None);
            let _ = req.respond(r);
        }
    }
    if stop_after_reply {
        app.request_stop();
    }
}

/// True for `POST /api/gateway/shutdown`.
fn is_shutdown_route(method: &Method, segs: &[&str]) -> bool {
    use crate::models::constants::gateway_stop::{SEGMENT_GATEWAY, SEGMENT_SHUTDOWN};
    *method == Method::Post && segs == [SEGMENT_GATEWAY, SEGMENT_SHUTDOWN]
}

fn reply_status(reply: &Reply) -> u16 {
    match reply {
        Reply::Json(code, _) | Reply::Empty(code) | Reply::Text(code, _, _) => *code,
        Reply::Stream(_) | Reply::Asset(_) | Reply::Static(_) => STATUS_OK,
    }
}

/// Emits the access-log event with status and duration.
fn record_access(reply: &Reply, started: Instant, method: &Method, path: &str) {
    let status = reply_status(reply);
    let duration_ms = started.elapsed().as_millis() as u64;
    info!(status, duration_ms, "request handled");
    if duration_ms >= crate::models::constants::slow_request::SLOW_REQUEST_THRESHOLD_MS
        && !matches!(reply, Reply::Stream(_))
    {
        let path = loggable_path(path);
        tracing::warn!(%method, path, status, elapsed_ms = duration_ms, "slow request");
    }
}

fn parse_query(q: &str) -> HashMap<String, String> {
    q.split('&')
        .filter(|kv| !kv.is_empty())
        .map(|kv| match kv.split_once('=') {
            Some((k, v)) => (decode_query(k), decode_query(v)),
            None => (decode_query(kv), String::new()),
        })
        .collect()
}

/// What became of one frame pushed into a bounded SSE channel.
#[derive(Debug, PartialEq, Eq)]
enum SendOutcome {
    Sent,
    Stalled,
    Closed,
}

/// Pushes `frame`, retrying a full channel for up to [`SSE_STALL_GRACE`].
fn send_frame(tx: &SyncSender<Vec<u8>>, frame: Vec<u8>) -> SendOutcome {
    send_frame_with(tx, frame, SSE_STALL_GRACE)
}

/// [`send_frame`] with an explicit grace: a channel still full once `grace`
/// has elapsed means a stalled client; a dropped receiver means a closed one.
fn send_frame_with(tx: &SyncSender<Vec<u8>>, frame: Vec<u8>, grace: Duration) -> SendOutcome {
    let deadline = crate::swr_cache::deadline_after(grace);
    let mut pending = frame;
    loop {
        match tx.try_send(pending) {
            Ok(()) => return SendOutcome::Sent,
            Err(TrySendError::Disconnected(_)) => return SendOutcome::Closed,
            Err(TrySendError::Full(returned)) => {
                let now = Instant::now();
                if now >= deadline {
                    return SendOutcome::Stalled;
                }
                pending = returned;
                thread::sleep(SSE_RETRY_INTERVAL.min(deadline - now));
            }
        }
    }
}

/// Forwards one frame; false means the stream must end. A stalled client
/// raises exactly one [`SSE_OVERFLOW_EVENT`] before its stream is closed.
fn forward_frame(
    app: &App,
    tx: &SyncSender<Vec<u8>>,
    frame: Vec<u8>,
    stream: &str,
    session_id: Option<&str>,
) -> bool {
    match send_frame(tx, frame) {
        SendOutcome::Sent => true,
        SendOutcome::Closed => false,
        SendOutcome::Stalled => {
            app.bus.emit(
                SSE_OVERFLOW_EVENT,
                json!({ "stream": stream, "sessionId": session_id, "capacity": SSE_CHANNEL_CAPACITY }),
            );
            false
        }
    }
}

/// A `Read` fed by a channel — the body of a streaming (SSE) response.
struct ChanReader {
    rx: Receiver<Vec<u8>>,
    buf: Vec<u8>,
    pos: usize,
}

/// Size of the chunks tiny_http emits; each batch is padded with an SSE comment to
/// `k*8192 + 1` bytes so live frames are pushed out at once.
const SSE_CHUNK: usize = 8192;

fn pad_sse_batch(batch: &mut Vec<u8>) {
    let mut target = (batch.len() / SSE_CHUNK + 1) * SSE_CHUNK + 1;
    if target < batch.len() + 3 {
        target += SSE_CHUNK;
    }
    batch.push(b':');
    batch.resize(target - 2, b' ');
    batch.extend_from_slice(b"\n\n");
}

impl Read for ChanReader {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.pos >= self.buf.len() {
            let mut batch = match self.rx.recv() {
                Ok(b) => b,
                Err(_) => return Ok(0),
            };
            while let Ok(more) = self.rx.try_recv() {
                batch.extend_from_slice(&more);
            }
            pad_sse_batch(&mut batch);
            self.buf = batch;
            self.pos = 0;
        }
        let n = out.len().min(self.buf.len() - self.pos);
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

fn sse(v: &Value) -> Vec<u8> {
    format!("data: {v}\n\n").into_bytes()
}

fn sse_ping() -> Vec<u8> {
    b": ping\n\n".to_vec()
}

fn res_reply(r: anyhow::Result<()>) -> Reply {
    match r {
        Ok(()) => ok(),
        Err(e) => api_err(e),
    }
}

/// Continues a conversation under its own id; a pipeline or workflow session continues in a new chat.
fn resume(app: &Arc<App>, id: &str, body: &Value) -> Reply {
    let Some(parent) = app.sessions.get(id) else {
        return err(STATUS_NOT_FOUND, SESSION_NOT_FOUND);
    };
    if parent.engine == ENGINE_PROMPT && !parent.is_automatic() {
        if !parent.status.is_final() {
            let reason = crate::models::constants::session_resume::RELAUNCH_NOT_ENDED;
            return err(STATUS_CONFLICT, reason);
        }
        let text = |name: &str| body[name].as_str().map(str::to_string);
        let change = StartRequest {
            follow_up: text("prompt").filter(|prompt| !prompt.trim().is_empty()),
            permission_mode: text("permissionMode"),
            max_budget_usd: body["maxBudgetUsd"].as_f64(),
            auto_close: body["autoClose"].as_bool(),
            ..Default::default()
        };
        return match app.sessions.relaunch(id, change) {
            Ok(record) => Reply::Json(STATUS_OK, json!(record)),
            Err(e) => api_err(e),
        };
    }
    match app.sessions.start(resume_request(parent, body)) {
        Ok(l) => Reply::Json(STATUS_OK, l.to_json()),
        Err(e) => api_err(e),
    }
}

/// The launch that resumes `parent` in the folder it worked in, for the same ticket.
fn resume_request(parent: SessionRecord, body: &Value) -> StartRequest {
    let prompt = body["prompt"]
        .as_str()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or(DEFAULT_RESUME_PROMPT);
    let mut origin: Origin =
        serde_json::from_value(body["origin"].clone()).unwrap_or_else(|_| Origin::new(ORIGIN_API));
    origin.r#ref = Some(parent.id.clone());
    origin.label = Some(
        format!("resume {}", parent.template_id.clone().unwrap_or_default())
            .trim()
            .to_string(),
    );
    let auto_close = body["autoClose"]
        .as_bool()
        .unwrap_or(origin.kind != ORIGIN_UI);
    StartRequest {
        project_id: parent.project_id.clone(),
        engine: Some(ENGINE_PROMPT.to_string()),
        prompt: Some(prompt.to_string()),
        permission_mode: Some(
            body["permissionMode"]
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or(parent.permission_mode.clone()),
        ),
        model: parent.model.clone(),
        max_budget_usd: body["maxBudgetUsd"].as_f64().or(parent.max_budget_usd),
        target: parent.target,
        title: body["title"].as_str().map(str::to_string),
        workspace: Some(crate::models::WorkspaceRequest {
            kind: crate::models::enums::WorkspaceKind::Path,
            ticket: None,
            name: None,
            path: Some(parent.cwd),
        }),
        resume_from: Some(parent.id),
        origin: Some(origin),
        auto_close: Some(auto_close),
        ..Default::default()
    }
}

/// Opens the ticket store for a route handler, once a vault root is in hand.
/// See [`ticket_store_or_503`] for the `503` answered when there is none.
fn open_ticket_store(vault_root: &str) -> anyhow::Result<TicketStore> {
    TicketStore::open(Path::new(vault_root))
}

/// Resolves the configured vault, answering `503` when there is none, then opens the
/// ticket store. A macro because it must `return` out of `route()`.
macro_rules! ticket_store_or_503 {
    ($app:expr) => {{
        if $app.vault_root.as_os_str().is_empty() {
            return Ok(err(SERVICE_UNAVAILABLE, NO_VAULT_MESSAGE));
        }
        open_ticket_store(&$app.vault_root.display().to_string())?
    }};
}
use ticket_store_or_503;

/// The project of a ticket and the repo segment its worktrees live under.
fn ticket_project(
    app: &App,
    store: &TicketStore,
    key: &str,
) -> Result<(Project, String), ApiError> {
    let local = store.get(key).ok().map(|(ticket, _, _)| ticket.service);
    let external = app
        .flows
        .as_ref()
        .and_then(|engine| engine.get(key).ok())
        .and_then(|state| {
            crate::flows::ticket_snapshot::project_name(&state.ticket).map(str::to_string)
        });
    let project_name = local.or(external).ok_or_else(|| ApiError {
        status: ApiStatus::NotFound,
        message: format!("{TICKET_NOT_FOUND_MESSAGE} {key}"),
    })?;
    let project = app.projects.get(&project_name).ok_or_else(|| ApiError {
        status: ApiStatus::NotFound,
        message: format!("{UNKNOWN_PROJECT_MESSAGE} {key}"),
    })?;
    let repo = aidp_core::vault::repo_segment(Path::new(&project.path));
    Ok((project, repo))
}

/// Worktrees the project holds under the vault that exist on disk.
fn held_worktrees(project: &Project, vault: &Path) -> usize {
    crate::worktrees::list(
        &*aidp_core::host_runner::current(),
        Path::new(&project.path),
        vault,
    )
    .iter()
    .filter(|entry| crate::worktrees::worktree_owner(&entry.path).is_some() && entry.path.exists())
    .count()
}

fn ensure_error(error: crate::worktrees::EnsureError) -> ApiError {
    let status = match error {
        crate::worktrees::EnsureError::BranchCheckedOutElsewhere { .. } => ApiStatus::Conflict,
        crate::worktrees::EnsureError::InvalidKey(_) => ApiStatus::BadRequest,
        crate::worktrees::EnsureError::Git(_) => ApiStatus::Upstream,
        crate::worktrees::EnsureError::Io(_) => ApiStatus::Io,
    };
    ApiError {
        status,
        message: error.to_string(),
    }
}

/// The local files a ticket worktree receives.
fn worktree_copy(app: &App) -> Result<Vec<String>, ApiError> {
    let provider = app.sessions.default_provider().map_err(|error| ApiError {
        status: ApiStatus::Config,
        message: error.to_string(),
    })?;
    Ok(crate::worktrees::default_copy(provider.as_ref()))
}

/// `POST /api/worktrees/ensure`: creates or reuses the ticket worktree.
/// Past the project's `caps.worktrees` the reply asks the step to wait instead.
fn ensure_worktree(
    app: &App,
    store: &TicketStore,
    key: &str,
) -> Result<WorktreeEnsureResponse, ApiError> {
    let (project, repo) = ticket_project(app, store, key)?;
    let project_path = Path::new(&project.path);
    let vault = store.vault_root();
    let path = crate::worktrees::worktree_path(vault, &repo, key);
    if !path.exists() {
        let config =
            aidp_integrations::flow_repo::load(project_path).map_err(|error| ApiError {
                status: ApiStatus::Config,
                message: error.to_string(),
            })?;
        if held_worktrees(&project, vault) >= config.caps.worktrees as usize {
            return Ok(WorktreeEnsureResponse {
                path: None,
                base_sha: None,
                reused: false,
                waiting_external: true,
                reason: Some(WORKTREE_CAP_REASON.to_string()),
            });
        }
    }
    let copy = worktree_copy(app)?;
    let base = crate::worktrees::ticket_base(store, key);
    let ensured = crate::worktrees::ensure_based(
        &*aidp_core::host_runner::current(),
        project_path,
        vault,
        &repo,
        key,
        &copy,
        base.as_deref(),
    )
    .map_err(ensure_error)?;
    let base_sha = crate::worktrees::base_sha_from(
        &*aidp_core::host_runner::current(),
        project_path,
        &ensured.workspace.path,
        base.as_deref(),
    )
    .map_err(|message| ApiError {
        status: ApiStatus::Upstream,
        message,
    })?;
    Ok(WorktreeEnsureResponse {
        path: Some(ensured.workspace.path.display().to_string()),
        base_sha: Some(base_sha),
        reused: ensured.reused,
        waiting_external: false,
        reason: None,
    })
}

/// The files below `root`, the checkout of a session or of a project; `missing` when there is none.
fn workspace_files(
    root: Option<String>,
    missing: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    use crate::models::constants::session_files::{DEFAULT_FILE_LIMIT, QUERY_FILTER, QUERY_LIMIT};
    let Some(root) = root else {
        return Ok(err(STATUS_NOT_FOUND, missing));
    };
    let list = crate::session_files::list_workspace_files(
        Path::new(&root),
        text_param(q, QUERY_FILTER).as_deref(),
        number_param(q, QUERY_LIMIT, DEFAULT_FILE_LIMIT),
    );
    Ok(Reply::Json(STATUS_OK, serde_json::to_value(list)?))
}

/// A query parameter that is present and not empty.
fn text_param(q: &HashMap<String, String>, key: &str) -> Option<String> {
    q.get(key).cloned().filter(|value| !value.is_empty())
}

/// A numeric query parameter, else `default`.
fn number_param(q: &HashMap<String, String>, key: &str, default: usize) -> usize {
    q.get(key)
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// One request, as the module of its first path segment receives it.
struct ApiRequest<'a> {
    app: &'a Arc<App>,
    method: &'a Method,
    segs: &'a [&'a str],
    q: &'a HashMap<String, String>,
    body: Value,
    creds: &'a ReqAuth<'a>,
}

/// Asks each domain module in turn; `None` when the route belongs to none of them.
fn domain_modules(
    app: &Arc<App>,
    m: &Method,
    path: &str,
    q: &HashMap<String, String>,
    body: &Value,
    creds: &ReqAuth<'_>,
) -> Option<Reply> {
    let runs = &app.native_runs;
    let flows = app.flows.as_ref();
    crate::catalog::handle(app.skill_root.clone(), m, path, body)
        .map(Reply::from)
        .or_else(|| {
            crate::doctor::http_routes::handle(app.doctor.as_ref(), flows, m, path).map(Reply::from)
        })
        .or_else(|| {
            flows
                .and_then(|engine| crate::flows::http_routes::handle(engine, m, path, q, body))
                .map(Reply::from)
        })
        .or_else(|| crate::ci_tests::handle(app, m, path).map(Reply::from))
        .or_else(|| crate::update::handle(app, m, path, body, creds.peer).map(Reply::from))
        .or_else(|| {
            crate::provider_settings::handle(app, m, path, body, creds.peer).map(Reply::from)
        })
        .or_else(|| crate::general_settings::handle(m, path, body).map(Reply::from))
        .or_else(|| crate::settings_routes::handle(app, m, path, body).map(Reply::from))
        .or_else(|| crate::unity_routes::handle(app, m, path, q, body).map(Reply::from))
        .or_else(|| crate::unity_inspect::handle(app, m, path, q, body).map(Reply::from))
        .or_else(|| crate::unity_captures::handle(app, m, path, q).map(Reply::from))
        .or_else(|| crate::manual_run::handle(app, m, path, body).map(Reply::from))
        .or_else(|| crate::model_routes::handle(app, m, path, q, body).map(Reply::from))
        .or_else(|| crate::memory_routes::handle(app, m, path, q, body).map(Reply::from))
        .or_else(|| crate::art_assets::handle(runs, m, path, q).map(Reply::from))
        .or_else(|| crate::local_view::handle(app, m, path, body).map(Reply::from))
        .or_else(|| crate::run_files::handle(runs, m, path).map(Reply::from))
        .or_else(|| crate::native_runs::http_routes::handle(runs, m, path, body).map(Reply::from))
}

/// Sends the request to the module of its domain, chosen by the first path segment. A new route goes
/// into that module, never here.
fn route(
    app: &Arc<App>,
    m: &Method,
    path: &str,
    query: &str,
    body: Value,
    creds: &ReqAuth<'_>,
) -> anyhow::Result<Reply> {
    let p = path.trim_start_matches("/api").trim_matches('/');
    let segs: Vec<&str> = if p.is_empty() {
        vec![]
    } else {
        p.split('/').collect()
    };
    let q = parse_query(query);
    if *m == Method::Options {
        return Ok(Reply::Empty(STATUS_NO_CONTENT));
    }
    match app.static_ui.lookup(m, path, creds.accept_encoding) {
        StaticLookup::File(file) => return Ok(Reply::Static(file)),
        StaticLookup::NotFound => return Ok(err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND)),
        StaticLookup::NotUi => {}
    }

    if let Some(reply) = domain_modules(app, m, path, &q, &body, creds) {
        return Ok(reply);
    }
    if segs.first() == Some(&FLOWS_SEGMENT) && app.flows.is_none() {
        return Ok(err(STATUS_UNAVAILABLE, FLOWS_UNAVAILABLE_MESSAGE));
    }

    if let Some(result) = crate::session_routes::handle(&app.sessions, m, &segs, &body) {
        return Ok(res_reply(result));
    }

    let request = ApiRequest {
        app,
        method: m,
        segs: &segs,
        q: &q,
        body,
        creds,
    };
    match segs.first().copied() {
        Some(
            "sessions"
            | "remote-sessions"
            | "provider-sessions"
            | crate::routes::EXTERNAL_SESSIONS_SEGMENT
            | crate::routes::CLAUDE_SESSIONS_SEGMENT
            | "terminals"
            | "queue",
        ) => sessions::route(request),
        Some("automations" | "automation-runs" | "hooks" | "presets") => {
            automations::route(request)
        }
        Some("projects" | "github") => projects::route(request),
        Some("worktrees" | "git") => worktrees::route(request),
        Some("tickets") => tickets::route(request),
        Some("prs") => prs::route(request),
        Some("dispatcher") => dispatcher::route(request),
        Some("usage" | "pixellab" | "cost") => usage::route(request),
        Some(
            "gateway"
            | "health"
            | "diagnostics"
            | "events"
            | "inbox"
            | "ui-prefs"
            | "hermes"
            | crate::models::constants::agent_tools::AGENT_TOOLS_SEGMENT
            | crate::models::constants::dictation::DICTATION_SEGMENT
            | crate::models::constants::mcp_configuration::RUNTIME_SEGMENT
            | crate::models::constants::mcp_servers::MCP_SEGMENT
            | crate::models::constants::mcp_hub::MCP_HUB_SEGMENT
            | "providers",
        ) => system::route(request),
        _ => Ok(err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND)),
    }
}

#[cfg(test)]
#[path = "../tests/unit/http_tests.rs"]
mod http_tests;

#[cfg(test)]
#[path = "../tests/unit/http_adopt_tests.rs"]
mod http_adopt_tests;

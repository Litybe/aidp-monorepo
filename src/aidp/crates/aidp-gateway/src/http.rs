//! HTTP API and SSE of the daemon, one thread per request; the `/api` prefix is optional.
//! A request body is bounded by [`MAX_BODY_BYTES`], checked after the access gate.

mod automations;
mod dispatcher;
mod projects;
mod prs;
mod session_control;
mod session_files;
mod sessions;
mod sse_sink;
mod system;
mod terminals;
mod tickets;
mod usage;
mod worktrees;

use crate::app_state::{shutdown_peer_allowed, App};
use crate::automations::AutomationEngine;
use crate::crypto::{ct_eq, hmac_sha256_hex};
use crate::models::constants::routes::QUERY_REFRESH;
use crate::models::constants::routes::QUERY_REPO;
use crate::models::constants::runtime_api::TOKEN_REQUIRED;
use crate::models::engine_seeds::EngineSeeds;
use crate::models::engines::Engines;
use crate::models::enums::body_error::BodyError;
use crate::models::enums::static_lookup::StaticLookup;
use crate::models::gate_context::GateContext;
use crate::models::origin_check::OriginCheck;
use crate::models::pr_detail_context::PrDetailContext;
use crate::models::pr_stores::PrStores;
use crate::models::request_head::RequestHead;
use crate::models::AdoptRequest;
use crate::presets::Presets;
use crate::ticket_worktrees::{ensure_worktree, ticket_project, worktree_copy};
use aidp_core::clock::{Clock, SystemClock};
use aidp_core::skills::skill_root;
use aidp_daemon_client::TOKEN_HEADER;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::engine::ENGINE_PROMPT;
use aidp_gateway_base::models::constants::http_api::FLOWS_SEGMENT;
use aidp_gateway_base::models::constants::http_api::NO_VAULT_MESSAGE;
use aidp_gateway_base::models::constants::http_api::PATH_REQUIRED_MESSAGE;
use aidp_gateway_base::models::constants::http_api::PROJECT_NOT_FOUND;
use aidp_gateway_base::models::constants::http_api::QUERY_LIMIT;
use aidp_gateway_base::models::constants::http_api::QUERY_PROJECT;
use aidp_gateway_base::models::constants::http_api::QUERY_STATUS;
use aidp_gateway_base::models::constants::http_api::SESSION_NOT_FOUND;
use aidp_gateway_base::models::constants::http_status::{
    STATUS_ACCEPTED, STATUS_BAD_GATEWAY, STATUS_BAD_REQUEST, STATUS_CONFLICT, STATUS_FORBIDDEN,
    STATUS_GATEWAY_TIMEOUT, STATUS_INTERNAL, STATUS_LOCKED, STATUS_NOT_FOUND, STATUS_NO_CONTENT,
    STATUS_OK, STATUS_TOO_LARGE, STATUS_UNAUTHORIZED, STATUS_UNAVAILABLE, STATUS_UNSUPPORTED,
};
use aidp_gateway_base::models::constants::static_ui::HEADER_VARY;
use aidp_gateway_base::models::constants::uploads::MAX_UPLOAD_BODY_BYTES;
use aidp_gateway_base::models::enums::{
    api_status::ApiStatus, origin_kind::OriginKind, session_status::SessionStatus,
};
use aidp_gateway_base::models::{
    origin::Origin, session_record::SessionRecord, start_request::StartRequest,
};
use aidp_gateway_base::observability::loggable_path;
use aidp_gateway_base::path_segments::api_segments;
use aidp_gateway_base::paths::state_dir;
use aidp_gateway_base::query_params::{flag_param, number_param};
use aidp_gateway_base::request_body::{invalid_body, parse_body, parse_body_or_default};
use aidp_gateway_base::time::{now_iso, now_ms};
use aidp_gateway_sessions::projects::{Project, Projects};
use aidp_gateway_sessions::sessions::SessionManager;
use aidp_tickets::ledger;
use aidp_tickets::model::{self, Actor, IssueType, Priority, Source, Status, Ticket};
use aidp_tickets::models::event::Event;
use aidp_tickets::models::list_filter::ListFilter;
use aidp_tickets::store::TicketStore;
use aidp_util::env::HOOK_TOKEN_ENV;
use aidp_util::env::READ_ONLY_ENV;
use aidp_util::env::{ENV_ALLOWED_ORIGINS, ENV_UI_TOKEN};
use aidp_util::env::{MAX_BODY_BYTES_ENV, MAX_INFLIGHT_REQUESTS_ENV};
use aidp_util::http::APPLICATION_JSON;
use aidp_util::http::AUTHORIZATION;
use aidp_util::http::BEARER_PREFIX;
use aidp_util::http::CONTENT_TYPE;
use aidp_util::http::EVENT_STREAM;
use aidp_util::paths::non_empty;
use aidp_util::sync::lock;
use aidp_util::url::decode_query;
use anyhow::anyhow;
use serde::Serialize;
use serde_json::{json, Value};
use sse_sink::sse_reader;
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

const DEFAULT_BODY_CAPACITY: usize = 8192;
const HEADER_CACHE_CONTROL: &str = "Cache-Control";
const HEADER_CONTENT_SECURITY_POLICY: &str = "Content-Security-Policy";
const HEADER_CONTENT_TYPE_OPTIONS: &str = "X-Content-Type-Options";
/// GitHub images do not change at a given URL: the browser keeps them a day, for this user only.
const CACHE_PRIVATE_DAY: &str = "private, max-age=86400";
const CSP_SANDBOX: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";
const NOSNIFF: &str = "nosniff";
const HEADER_ORIGIN: &str = "Origin";
const CORS_MAX_AGE: &str = "86400";
const CORS_ALLOWED_HEADERS: &str = "Content-Type, Authorization, X-Aidp-Token";
const CACHE_NO_CACHE: &str = "no-cache";
/// Minimum `AIDP_UI_TOKEN` length to listen off-loopback.
const MIN_LAN_TOKEN_LEN: usize = 32;
use crate::models::constants::unified_sessions::{DEFAULT_LIMIT, ORIGIN_EXTERNAL};
use aidp_gateway_base::models::constants::http_api::QUERY_PROVIDER;
const CACHE_INVALIDATOR_THREAD: &str = "cache-invalidator";
const MEMORY_EVENT_PREFIX: &str = "memory.";
const ROUTE_NOT_FOUND: &str = "not found";
const UNAUTHORIZED_MESSAGE: &str = "unauthorized";
const INVALID_JSON_MESSAGE: &str = "invalid JSON body";
const FLOWS_UNAVAILABLE_MESSAGE: &str = "flows unavailable: no vault";

/// The JSON answer of a launch: a native run acknowledgement, or the session launch unchanged.
fn launched_reply(launched: aidp_gateway_base::models::enums::launched_run::LaunchedRun) -> Reply {
    use crate::models::native_launch_accepted::NativeLaunchAccepted;
    use aidp_gateway_base::models::enums::engine::Engine;
    use aidp_gateway_base::models::enums::launched_run::LaunchedRun;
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

/// Default ceiling on concurrently running request threads (override:
/// `AIDP_MAX_INFLIGHT_REQUESTS`, see [`parse_max_inflight_requests`]).
pub const MAX_INFLIGHT_REQUESTS: usize = 256;

/// Error message of the `503` answered when every request slot is taken.
pub const TOO_MANY_REQUESTS_MESSAGE: &str = "too many requests in flight";

/// Error message of the `503` answered when every stream slot is taken.
pub const TOO_MANY_STREAMS_MESSAGE: &str = "too many open streams";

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
/// How often a session stream looks for new events.
const SSE_SESSION_POLL: Duration = Duration::from_millis(250);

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

/// One taken slot of a bounded counter; dropping it, panic included, releases the slot.
struct CounterSlot {
    counter: Arc<AtomicUsize>,
}

impl CounterSlot {
    fn acquire(counter: &Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        CounterSlot {
            counter: Arc::clone(counter),
        }
    }

    /// A slot only while fewer than `max` are taken.
    fn try_acquire(counter: &Arc<AtomicUsize>, max: usize) -> Option<Self> {
        let previous = counter.fetch_add(1, Ordering::SeqCst);
        let slot = CounterSlot {
            counter: Arc::clone(counter),
        };
        (previous < max).then_some(slot)
    }
}

impl Drop for CounterSlot {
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
            .any(|h| h.field.equiv("Transfer-Encoding")),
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
    let guard = CounterSlot {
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
            let taken = lock(&thread_slot).take();
            if let Some((request, _guard)) = taken {
                refuse_saturated(request);
            }
        });
    if spawned.is_err() {
        let taken = lock(&slot).take();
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
    warn!(method = %request.method(), path = %logged_path, status = STATUS_UNAVAILABLE, "request refused: {message}");
    let body = ApiError::refused(STATUS_UNAVAILABLE, message).1.to_string();
    let mut response = Response::from_string(body).with_status_code(StatusCode(STATUS_UNAVAILABLE));
    response.add_header(hdr(CONTENT_TYPE, APPLICATION_JSON));
    let _ = request.respond(response);
}

/// Host name of this machine, trusted for the loopback token exemption.
const HOST_LOCALHOST: &str = "localhost";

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
    parse_max_body_bytes(std::env::var(MAX_BODY_BYTES_ENV).ok().as_deref())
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
    shutdown: Arc<aidp_gateway_base::shutdown::Shutdown>,
    stop_requests: Receiver<()>,
    accept_thread: Option<std::thread::JoinHandle<()>>,
    flows_background: Option<aidp_gateway_flows::flows::recovery::Background>,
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
        if let Err(error) = aidp_state::db::checkpoint_open_databases() {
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

impl From<aidp_gateway_base::models::flow_reply::FlowReply> for Reply {
    fn from(reply: aidp_gateway_base::models::flow_reply::FlowReply) -> Self {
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
    let (code, body) = ApiError::refused(code, msg);
    Reply::Json(code, body)
}

fn ok() -> Reply {
    Reply::Json(STATUS_OK, json!({ "ok": true }))
}

/// Maps a PR route result onto its HTTP reply, keeping the machine-read `reason` of a 404.
fn pr_reply<T: serde::Serialize>(
    result: Result<T, aidp_gateway_flows::prs::PrRouteError>,
) -> Reply {
    match result.and_then(|value| Ok(serde_json::to_value(value)?)) {
        Ok(value) => Reply::Json(STATUS_OK, value),
        Err(error) => Reply::Json(error.status(), error.body()),
    }
}

/// Runs a PR page handler with the shared caches, stores and the real `gh` runner.
fn pr_detail_call<T>(
    app: &App,
    input: Result<T, String>,
    handler: impl FnOnce(
        &PrDetailContext<'_>,
        T,
    ) -> Result<Value, aidp_gateway_flows::prs::PrRouteError>,
) -> Reply {
    pr_detail_call_in(app, None, input, handler)
}

/// Like `pr_detail_call`, with the checkout the handler may read.
fn pr_detail_call_in<T>(
    app: &App,
    workspace_root: Option<&std::path::Path>,
    input: Result<T, String>,
    handler: impl FnOnce(
        &PrDetailContext<'_>,
        T,
    ) -> Result<Value, aidp_gateway_flows::prs::PrRouteError>,
) -> Reply {
    let input = match input {
        Ok(input) => input,
        Err(message) => return err(STATUS_BAD_REQUEST, message),
    };
    let runner = aidp_core::host_runner::current();
    let runner = &*runner;
    let bot_authors = aidp_integrations::squad::config::load_config_or_warn().bot_authors;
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
                item["provider"] = json!(provider);
                item
            })
            .collect(),
    )
}

fn api_err(e: impl Into<ApiError>) -> Reply {
    let api_error: ApiError = e.into();
    let (status, body) = api_error.reply();
    Reply::Json(status, body)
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
fn import_legacy_state(
    database: &Arc<aidp_state::db::StateDb>,
    vault_root: &Path,
    state_dir: &Path,
) {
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
    aidp_gateway_base::store::ensure_dir(&config.state_dir);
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
    mut environment: crate::models::runtime_environment::RuntimeEnvironment,
    daemon_lock: crate::daemon_lock::DaemonLock,
) -> anyhow::Result<ServeHandle> {
    let static_ui = crate::static_ui::StaticUi::open(environment.ui_dir.as_deref())?;
    let purge_database = open_state(&config)?;
    let shutdown = Arc::new(aidp_gateway_base::shutdown::Shutdown::new());
    let (stop_requests, stop_receiver) = channel::<()>();

    let (port, gateway_url) = advertise(&listener, &mut config.allowed_origins)?;

    let bus = Arc::new(Bus::new());
    let projects = Arc::new(Projects::load(&config.state_dir));
    let sessions = build_sessions(&config, &gateway_url, &mut environment, &bus, &projects)?;
    let model = build_model(&config, environment.model_loader.clone(), &bus);
    let Engines {
        native_runs,
        launcher,
        automations,
        presets,
        dispatcher,
        pr_status,
        flows,
        flows_background,
        purge_thread,
    } = start_engines(
        &config,
        EngineSeeds {
            sessions: &sessions,
            projects: &projects,
            bus: &bus,
            model: &model,
            shutdown: &shutdown,
        },
        purge_database,
    );
    let PrStores {
        squad_prs,
        pr_marks,
        pr_attention,
        pr_comment_state,
        pr_drafts,
        pr_viewed,
        pr_fix_trackings,
    } = open_pr_stores(&config.state_dir, &projects);
    let doctor = flows
        .as_ref()
        .map(|engine| build_doctor(&config, engine, &native_runs, &projects));
    let doctor_thread = doctor.as_ref().map(|doctor| doctor.spawn(shutdown.clone()));
    let memory = start_memory(&config, &bus, model, &native_runs, &projects);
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
        vault_root: non_empty(&config.vault_root).map(Path::to_path_buf),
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
    let accept_thread = spawn_accept_loop(app, Arc::clone(&server));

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

/// Opens the state of the configured vault and imports what predates it; `None` without a vault.
fn open_state(config: &HttpConfig) -> anyhow::Result<Option<Arc<aidp_state::db::StateDb>>> {
    let Some(vault) = non_empty(&config.vault_root) else {
        return Ok(None);
    };
    let database = aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&config.state_dir))?;
    aidp_state::vault_binding::bind_vault(vault, database.clone());
    aidp_tickets::config::apply_system_settings(vault);
    import_legacy_state(&database, vault, &config.state_dir);
    let backfill_database = database.clone();
    std::thread::spawn(move || {
        match aidp_gateway_sessions::pixellab_usage::backfill_runs(&backfill_database) {
            Ok(filled) if filled > 0 => {
                tracing::info!("recorded the Pixellab usage of {filled} imported run(s)")
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "Pixellab usage not backfilled"),
        }
    });
    Ok(Some(database))
}

/// Allows the daemon's own origins and returns its port with the URL its children call.
fn advertise(
    listener: &TcpListener,
    allowed_origins: &mut Vec<String>,
) -> anyhow::Result<(u16, String)> {
    let port = listener.local_addr()?.port();
    let bound_ip = listener.local_addr()?.ip();
    let lan_ips = if bound_ip.is_unspecified() {
        detect_lan_ips()
    } else {
        Vec::new()
    };
    add_own_origins(allowed_origins, port, bound_ip, &lan_ips);
    let gateway_url = format!(
        "{}:{port}",
        if listener.local_addr()?.is_ipv6() {
            aidp_gateway_base::models::constants::flow_execution::LOOPBACK_HTTP_V6
        } else {
            aidp_gateway_base::models::constants::flow_execution::LOOPBACK_HTTP
        }
    );
    Ok((port, gateway_url))
}

/// Loads the session manager with its child environment and MCP configurations, which it takes
/// out of `environment`.
fn build_sessions(
    config: &HttpConfig,
    gateway_url: &str,
    environment: &mut crate::models::runtime_environment::RuntimeEnvironment,
    bus: &Arc<Bus>,
    projects: &Arc<Projects>,
) -> anyhow::Result<Arc<SessionManager>> {
    let mut child_environment = std::mem::take(&mut environment.child_environment);
    if let Some(root) = &environment.skill_root {
        child_environment.insert(
            aidp_util::env::SKILL_ROOT_ENV.to_string(),
            root.to_string_lossy().to_string(),
        );
    }
    child_environment.extend(runtime_environment(config, gateway_url));
    let sessions = SessionManager::try_load(&config.state_dir, bus.clone(), projects.clone())?
        .with_runtime_environment(child_environment);
    let sessions = match environment.mcp_catalog.take() {
        Some(reader) => sessions.with_mcp_catalog(reader),
        None => sessions,
    };
    for (configuration_id, configuration) in
        std::mem::take(&mut environment.initial_mcp_configurations)
    {
        sessions
            .mcp_configurations()
            .upsert(configuration_id, configuration)?;
    }
    Ok(sessions)
}

fn build_model(
    config: &HttpConfig,
    loader: Option<Arc<dyn aidp_gateway_runs::model_service::ModelLoader>>,
    bus: &Arc<Bus>,
) -> Arc<aidp_gateway_runs::model_service::ModelService> {
    match loader {
        Some(loader) => aidp_gateway_runs::model_service::ModelService::with_loader(
            &config.state_dir,
            bus.clone(),
            loader,
        ),
        None => aidp_gateway_runs::model_service::ModelService::new(&config.state_dir, bus.clone()),
    }
}

/// Builds the run, automation, dispatch and flow engines, resumes what was in flight and starts
/// the purge loop.
fn start_engines(
    config: &HttpConfig,
    seeds: EngineSeeds<'_>,
    purge_database: Option<Arc<aidp_state::db::StateDb>>,
) -> Engines {
    let EngineSeeds {
        sessions,
        projects,
        bus,
        model,
        shutdown,
    } = seeds;
    let native_runs = build_native_runs(config, sessions, projects, bus, model);
    let launcher = Arc::new(aidp_gateway_runs::launcher::RunLauncher::new(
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
    aidp_gateway_sessions::runs::start_watcher(sessions.clone(), bus.clone(), shutdown.clone());
    warm_caches(sessions, projects);
    let presets = Arc::new(Presets::load(&config.state_dir, bus.clone()));
    let dispatcher = crate::dispatcher::Dispatcher::new_with_launcher(
        config.vault_root.clone(),
        sessions.clone(),
        launcher.clone(),
        projects.clone(),
        bus.clone(),
    );
    dispatcher.spawn(shutdown.clone());
    let pr_status = Arc::new(aidp_gateway_flows::prs::PrStatusCache::new(Box::new(
        aidp_core::clock::SystemClock,
    )));
    let (flows, flows_background) = start_flow_engine(
        config, sessions, projects, bus, shutdown, &pr_status, &launcher,
    )
    .unzip();
    if let Some(engine) = flows.as_ref() {
        dispatcher.attach_flows(engine.clone());
    }

    native_runs.resume_all();
    sessions.drain_resumed();
    let purge_thread = crate::purge_loop::spawn(
        purge_steps(&native_runs, sessions, flows.as_ref(), purge_database),
        Default::default(),
        shutdown.clone(),
    );
    Engines {
        native_runs,
        launcher,
        automations,
        presets,
        dispatcher,
        pr_status,
        flows,
        flows_background,
        purge_thread,
    }
}

/// Reads the external sessions and indexes the Unity projects off the start path.
fn warm_caches(sessions: &Arc<SessionManager>, projects: &Arc<Projects>) {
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
}

fn open_pr_stores(state_dir: &Path, projects: &Arc<Projects>) -> PrStores {
    let squad_prs = crate::squad_prs::SquadPrsCache::persisted(
        Box::new(aidp_core::clock::SystemClock),
        Box::new(crate::squad_prs::GhSquadFetcher::new(
            projects.clone(),
            state_dir,
        )),
        state_dir
            .join(crate::squad_prs::SQUAD_REPOS_CACHE_DIR)
            .join(crate::squad_prs::SQUAD_SNAPSHOT_FILE),
    );
    PrStores {
        squad_prs,
        pr_marks: crate::pr_marks::PrMarks::new(state_dir),
        pr_attention: crate::pr_attention::PrAttention::new(state_dir),
        pr_comment_state: crate::pr_comment_state::PrCommentState::new(state_dir),
        pr_drafts: crate::pr_drafts::PrDrafts::new(state_dir),
        pr_viewed: crate::pr_viewed::PrViewed::new(state_dir),
        pr_fix_trackings: Arc::new(crate::pr_fix_tracking::PrFixTrackings::new(state_dir)),
    }
}

/// Opens the memory hub, starts the model when set to and the background ingestion.
fn start_memory(
    config: &HttpConfig,
    bus: &Arc<Bus>,
    model: Arc<aidp_gateway_runs::model_service::ModelService>,
    native_runs: &Arc<aidp_gateway_runs::native_runs::NativeRunManager>,
    projects: &Arc<Projects>,
) -> Arc<crate::memory_ingest::MemoryHub> {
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
    memory
}

/// Serves each request on its own thread, refusing those past the in-flight ceiling.
fn spawn_accept_loop(app: Arc<App>, server: Arc<Server>) -> thread::JoinHandle<()> {
    let refusals = Arc::new(AtomicUsize::new(0));
    let overflow = spawn_overflow_refuser();
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            if app.inflight_requests.load(Ordering::SeqCst) >= app.max_inflight_requests {
                refuse_from_accept_thread(request, &refusals, &overflow);
                continue;
            }
            let slot = CounterSlot::acquire(&app.inflight_requests);
            let app = app.clone();
            thread::spawn(move || {
                handle(app, request, slot);
            });
        }
    })
}

/// Drops the cached memory listings on a memory event.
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
    use aidp_daemon_client::ENV_GATEWAY_URL as GATEWAY_URL_ENV;
    use aidp_util::env::{ENV_UI_TOKEN as UI_TOKEN_ENV, GATEWAY_DIR_ENV, VAULT_ENV};
    BTreeMap::from([
        (GATEWAY_URL_ENV.to_string(), gateway_url.to_string()),
        (
            GATEWAY_DIR_ENV.to_string(),
            config.state_dir.to_string_lossy().to_string(),
        ),
        (UI_TOKEN_ENV.to_string(), config.ui_token.clone()),
        (
            VAULT_ENV.to_string(),
            non_empty(&config.vault_root).map_or_else(
                || aidp_core::vault::VAULT_DISABLED.to_string(),
                |vault| vault.to_string_lossy().to_string(),
            ),
        ),
    ])
}

/// Builds the native run executor over the daemon's own session manager.
fn build_native_runs(
    config: &HttpConfig,
    sessions: &Arc<SessionManager>,
    projects: &Arc<Projects>,
    bus: &Arc<Bus>,
    model: &Arc<aidp_gateway_runs::model_service::ModelService>,
) -> Arc<aidp_gateway_runs::native_runs::NativeRunManager> {
    let clock: Arc<dyn aidp_core::clock::Clock> = Arc::new(aidp_core::clock::SystemClock);
    let budget = Arc::new(aidp_gateway_flows::flows::registry::RateLimitGuard::new(
        sessions.clone(),
        config.vault_root.clone(),
        clock,
    ));
    aidp_gateway_runs::native_runs::NativeRunManager::new(
        aidp_gateway_runs::native_runs::NativeDeps::new(
            sessions.clone(),
            projects.clone(),
            bus.clone(),
            budget,
            Arc::new(aidp_gateway_base::models::local_lock::LocalLock::default()),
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
    shutdown: &Arc<aidp_gateway_base::shutdown::Shutdown>,
    pr_status: &Arc<aidp_gateway_flows::prs::PrStatusCache>,
    launcher: &Arc<aidp_gateway_runs::launcher::RunLauncher>,
) -> Option<(
    Arc<aidp_gateway_flows::flows::FlowEngine>,
    aidp_gateway_flows::flows::recovery::Background,
)> {
    use aidp_gateway_base::models::flow_engine_config::FlowEngineConfig;
    use aidp_gateway_flows::{
        flows::{registry, FlowEngine},
        models::Ports,
    };
    non_empty(&config.vault_root)?;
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
        lock: Arc::new(
            aidp_gateway_sessions::models::session_lock::SessionLock::new(sessions.clone()),
        ),
        bus: bus.clone(),
        clock,
        ids: Arc::new(aidp_core::id::SystemIdGen),
        runner: Arc::new(
            aidp_gateway_flows::models::flow_process_runner::FlowProcessRunner::new(
                aidp_core::host_runner::current(),
                sessions.runtime_environment(),
                sessions
                    .runtime_environment()
                    .get(aidp_util::env::AIDP_BIN_ENV)
                    .cloned()
                    .or_else(aidp_gateway_flows::flows::process_runner::aidp_program),
            ),
        ),
        lock_wait: aidp_gateway_flows::flows::FLOW_LOCK_WAIT,
    };
    let flow_dirs = sessions
        .configured_skill_root()
        .map(|root| vec![root.join(aidp_gateway_flows::flows::FLOW_TEMPLATES_DIR)])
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
    aidp_gateway_flows::flows::recovery::resume_all(&engine);
    let background = aidp_gateway_flows::flows::recovery::spawn_background(
        &engine,
        shutdown.clone(),
        aidp_gateway_flows::flows::recovery::TICK_INTERVAL,
    );
    Some((engine, background))
}

/// The purges the resident loop runs, in order: runs, sessions, routing log, flows, archived tickets.
fn purge_steps(
    native_runs: &Arc<aidp_gateway_runs::native_runs::NativeRunManager>,
    sessions: &Arc<SessionManager>,
    flows: Option<&Arc<aidp_gateway_flows::flows::FlowEngine>>,
    database: Option<Arc<aidp_state::db::StateDb>>,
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
            aidp_gateway_base::retention::purge_archived_tickets(&database)
        }));
    }
    steps
}

/// Builds the pipeline doctor over the flow engine and the native runs. Its thread starts
/// later, outside the start path, and its first pass waits for the daemon to be up.
fn build_doctor(
    config: &HttpConfig,
    engine: &Arc<aidp_gateway_flows::flows::FlowEngine>,
    native_runs: &Arc<aidp_gateway_runs::native_runs::NativeRunManager>,
    projects: &Arc<Projects>,
) -> Arc<crate::doctor::Doctor> {
    use aidp_gateway_base::models::constants::doctor::FIRST_TICK_DELAY;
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
            std::env::var_os(aidp_util::env::ENV_SOURCE_ROOT).map(PathBuf::from),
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
) -> aidp_gateway_base::models::ticket_locator::TicketLocator {
    let flows = aidp_gateway_flows::flows::store::FlowStore::new(vault_root.clone(), state_dir);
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
                .and_then(aidp_gateway_flows::flows::ticket_snapshot::ticket)
        })?;
        let project_name = state
            .as_ref()
            .and_then(|state| {
                aidp_gateway_flows::flows::ticket_snapshot::project_name(&state.ticket)
            })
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
            if let Some(warning) = aidp_gateway_base::paths::state_dir_mismatch_warning(
                &dir,
                state_dir().ok().as_deref(),
            ) {
                warn!("{warning}");
            }
            dir
        }
        None => state_dir()?,
    };
    aidp_gateway_base::store::ensure_dir(&dir);
    let daemon_lock = crate::daemon_lock::DaemonLock::acquire(&dir)?;
    let hook_token = std::env::var(HOOK_TOKEN_ENV).unwrap_or_default();
    if hook_token.is_empty() {
        warn!("AIDP_HOOK_TOKEN not set — inbound webhooks (/api/hooks/:id) are disabled");
    }
    let ui_token = std::env::var(ENV_UI_TOKEN).unwrap_or_default();
    check_lan_bind_token(bind, &ui_token)?;
    if ui_token.is_empty() {
        warn!("AIDP_UI_TOKEN not set — off-loopback callers get 401 on every route");
    }
    let read_only = aidp_util::env::is_enabled(&std::env::var(READ_ONLY_ENV).unwrap_or_default());
    if read_only {
        info!("AIDP_READ_ONLY — POST/PUT/PATCH/DELETE refused outside /api/hooks");
    }
    if let Ok(raw) = std::env::var(MAX_BODY_BYTES_ENV) {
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
        allowed_origins = aidp_gateway_sessions::general_settings::allowed_origins(
            &aidp_gateway_sessions::general_settings::stored(),
        );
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
    aidp_util::text::comma_list(raw)
        .map(str::to_string)
        .collect()
}

fn hdr(k: &str, v: &str) -> Header {
    Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("valid header")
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
    use aidp_gateway_base::models::constants::settings::SETTINGS_SEGMENT;
    use aidp_gateway_base::models::constants::{
        http_api::PROVIDERS_SEGMENT as SEGMENT_PROVIDERS, provider_settings::SEGMENT_ROUTE_PREVIEW,
    };
    segs == [aidp_gateway_base::models::constants::model_service::SEGMENT_EMBED]
        || segs == [SETTINGS_SEGMENT, SEGMENT_PROVIDERS, SEGMENT_ROUTE_PREVIEW]
}

fn gate(request: &GateContext<'_>) -> Gate {
    let &GateContext {
        origin,
        is_loopback,
        ui_token,
        given,
        read_only,
        method: m,
        segs,
    } = request;
    if *m == Method::Options {
        return Gate::Allow;
    }
    if segs.first() == Some(&"hooks") {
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

/// The whole body of `reader`: a failed read and a body shorter than announced are refused.
fn read_bounded(
    reader: impl Read,
    declared: Option<usize>,
    max: usize,
) -> Result<Vec<u8>, BodyError> {
    let capacity = declared.map_or(DEFAULT_BODY_CAPACITY, |n| n.min(max));
    let mut buf = Vec::with_capacity(capacity);
    reader
        .take((max as u64).saturating_add(1))
        .read_to_end(&mut buf)?;
    if bound_body(Some(buf.len()), max) == BodyBound::TooLarge {
        return Err(BodyError::TooLarge);
    }
    match declared {
        Some(declared) if buf.len() < declared => Err(BodyError::Truncated {
            declared,
            received: buf.len(),
        }),
        _ => Ok(buf),
    }
}

/// The JSON body of an allowed request, or the reply refusing it. An empty body is `{}`;
/// a non-empty unparsable one is a `400`.
fn read_body(req: &mut Request, method: &Method, max: usize) -> Result<(Value, Vec<u8>), Reply> {
    if bound_body(req.body_length(), max) == BodyBound::TooLarge {
        return Err(too_large(max));
    }
    let declared = req.body_length();
    let buf = read_bounded(req.as_reader(), declared, max).map_err(|error| match error {
        BodyError::TooLarge => too_large(max),
        _ => err(STATUS_BAD_REQUEST, error),
    })?;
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
    let mut m = lock(&app.sse_tokens);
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

/// The bearer token: `Authorization: Bearer`, else `X-Aidp-Token`. Never the query string.
fn bearer_token(auth: &str, xtoken: &str) -> String {
    auth.strip_prefix(BEARER_PREFIX)
        .unwrap_or(xtoken)
        .to_string()
}

impl ReqAuth<'_> {
    fn bearer(&self) -> String {
        bearer_token(self.auth, self.xtoken)
    }
}

fn handle(app: Arc<App>, mut req: Request, slot: CounterSlot) {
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
    let head = read_head(&req, method, &url);
    let decision = authenticate(&app, &head, req.remote_addr().map(|peer| peer.ip()));
    let (reply, stop_after_reply) = dispatch(&app, &mut req, &head, decision);
    record_access(&reply, started, &head.method, &head.path);
    let cors = cors_headers(&app.allowed_origins, &head);
    let _slot = write_reply(&app, req, reply, cors, &head.accept_encoding, slot);
    if stop_after_reply {
        app.request_stop();
    }
}

/// Copies out of the request what authentication, routing and the response headers read.
fn read_head(req: &Request, method: Method, url: &str) -> RequestHead {
    let (path, query) = match url.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (url.to_string(), String::new()),
    };
    RequestHead {
        method,
        path,
        query,
        auth: header_value(req, AUTHORIZATION),
        xtoken: header_value(req, TOKEN_HEADER),
        origin: header_value(req, HEADER_ORIGIN),
        hub_sig: header_value(req, "X-Hub-Signature-256"),
        github_event: header_value(req, "X-GitHub-Event"),
        accept_encoding: header_value(
            req,
            aidp_gateway_base::models::constants::static_ui::HEADER_ACCEPT_ENCODING,
        ),
        host: header_value(req, "Host"),
    }
}

/// Decides whether the request may be served, consuming its SSE token if it carries one.
fn authenticate(app: &App, head: &RequestHead, peer: Option<IpAddr>) -> Gate {
    let method = &head.method;
    let origin = OriginCheck {
        origin: &head.origin,
        allowed: &app.allowed_origins,
    };
    let is_loopback = peer
        .map(|ip| ip.is_loopback() && !app.require_loopback_token)
        .unwrap_or(false)
        && loopback_host_trusted(&head.host, &app.allowed_origins);
    let gate_names = api_segments(&head.path);
    let segs_for_gate: Vec<&str> = gate_names.iter().map(String::as_str).collect();
    let query_for_gate = parse_query(&head.query);
    let mut given = bearer_token(&head.auth, &head.xtoken);
    let mut es_invalid = false;
    if *method == Method::Get && segs_for_gate.as_slice() == ["events"] {
        if let Some(es) = query_for_gate.get("es").filter(|v| !v.is_empty()) {
            if consume_sse_token(app, es) {
                given = app.ui_token.clone();
            } else {
                es_invalid = !is_loopback;
            }
        }
    }

    let confidential_configuration = segs_for_gate.as_slice()
        == [
            aidp_gateway_base::models::constants::mcp_configuration::RUNTIME_SEGMENT,
            aidp_gateway_base::models::constants::mcp_configuration::CONFIGURATIONS_SEGMENT,
        ];
    // The UI build holds no data: it is served without a token, off-loopback too. Every
    // `/api/*` route keeps the gate below.
    let static_public = matches!(*method, Method::Get | Method::Head)
        && app.static_ui.root().is_some()
        && !crate::static_ui::is_api_path(&head.path);
    let local_view_public = crate::local_view::is_view_get(method, &head.path);
    if static_public || local_view_public {
        Gate::Allow
    } else if es_invalid
        || (confidential_configuration
            && (app.ui_token.is_empty() || !ct_eq(&given, &app.ui_token)))
    {
        Gate::Unauthorized
    } else {
        gate(&GateContext {
            origin,
            is_loopback,
            ui_token: &app.ui_token,
            given: &given,
            read_only: app.read_only,
            method,
            segs: &segs_for_gate,
        })
    }
}

/// Answers a gated request; the flag asks the caller to stop the daemon once the reply is sent.
fn dispatch(
    app: &Arc<App>,
    req: &mut Request,
    head: &RequestHead,
    decision: Gate,
) -> (Reply, bool) {
    let method = &head.method;
    let gate_names = api_segments(&head.path);
    let segs_for_gate: Vec<&str> = gate_names.iter().map(String::as_str).collect();
    let mut stop_after_reply = false;
    let reply = match decision {
        Gate::ForbiddenOrigin => {
            drain_body(req);
            err(STATUS_FORBIDDEN, "forbidden origin")
        }
        Gate::Unauthorized => {
            drain_body(req);
            err(STATUS_UNAUTHORIZED, UNAUTHORIZED_MESSAGE)
        }
        Gate::ReadOnly => {
            drain_body(req);
            err(
                STATUS_FORBIDDEN,
                "read-only mode: set AIDP_READ_ONLY=0 to allow writes",
            )
        }
        Gate::Allow if is_shutdown_route(method, &segs_for_gate) => {
            drain_body(req);
            if shutdown_peer_allowed(req.remote_addr().map(|peer| peer.ip())) {
                stop_after_reply = true;
                let already_stopping = app.stopping.load(Ordering::SeqCst);
                Reply::Json(
                    aidp_gateway_base::models::constants::http_status::STATUS_ACCEPTED,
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
                    "shutdown is accepted from the loopback address only",
                )
            }
        }
        Gate::Allow => {
            let limit = route_body_limit(method, &segs_for_gate, app.max_body_bytes);
            let body = read_body(req, method, limit);
            drain_body(req);
            match body {
                Err(r) => r,
                Ok((body_json, raw)) => {
                    let creds = ReqAuth {
                        auth: &head.auth,
                        xtoken: &head.xtoken,
                        hub_sig: &head.hub_sig,
                        github_event: &head.github_event,
                        raw_body: &raw,
                        accept_encoding: &head.accept_encoding,
                        peer: req.remote_addr().map(|peer| peer.ip()).filter(|ip| {
                            !ip.is_loopback()
                                || loopback_host_trusted(&head.host, &app.allowed_origins)
                        }),
                    };
                    match route(app, method, &head.path, &head.query, body_json, &creds) {
                        Ok(r) => r,
                        Err(e) => api_err(e),
                    }
                }
            }
        }
    };
    (reply, stop_after_reply)
}

/// The CORS headers owed to the request's origin.
fn cors_headers(allowed: &[String], head: &RequestHead) -> Vec<Header> {
    let origin_allowed = OriginCheck {
        origin: &head.origin,
        allowed,
    }
    .is_allowed();
    let mut cors: Vec<Header> = Vec::new();
    if origin_allowed {
        cors.push(hdr("Access-Control-Allow-Origin", &head.origin));
        cors.push(hdr(HEADER_VARY, HEADER_ORIGIN));
    }
    if head.origin.is_empty() || origin_allowed {
        cors.push(hdr("Access-Control-Allow-Headers", CORS_ALLOWED_HEADERS));
        cors.push(hdr("Access-Control-Allow-Methods", CORS_METHODS));
        if head.method == Method::Options {
            cors.push(hdr("Access-Control-Max-Age", CORS_MAX_AGE));
        }
    }
    cors
}

/// Sends the reply. A stream gives the request slot back as soon as it starts; every other reply
/// returns it, for the caller to hold until the request is over.
fn write_reply(
    app: &App,
    req: Request,
    reply: Reply,
    cors: Vec<Header>,
    accept_encoding: &str,
    slot: CounterSlot,
) -> Option<CounterSlot> {
    match reply {
        Reply::Json(code, v) => send_json(req, code, v, accept_encoding, cors),
        Reply::Empty(code) => send_with(req, Response::empty(StatusCode(code)), cors),
        Reply::Text(code, body, content_type) => {
            let mut r = Response::from_string(body).with_status_code(StatusCode(code));
            r.add_header(hdr(CONTENT_TYPE, content_type));
            send_with(req, r, cors);
        }
        Reply::Asset(asset) => send_asset(req, asset, cors),
        Reply::Static(file) => send_static(req, file, cors),
        Reply::Stream(reader) => {
            send_stream(app, req, reader, cors, slot);
            return None;
        }
    }
    Some(slot)
}

fn send_with<R: Read>(req: Request, mut response: Response<R>, cors: Vec<Header>) {
    for h in cors {
        response.add_header(h);
    }
    let _ = req.respond(response);
}

fn send_json(req: Request, code: u16, v: Value, accept_encoding: &str, cors: Vec<Header>) {
    let (body, encoding) = crate::static_ui::encode_json(v.to_string(), accept_encoding);
    let mut r = Response::from_data(body).with_status_code(StatusCode(code));
    r.add_header(hdr(CONTENT_TYPE, APPLICATION_JSON));
    r.add_header(hdr(
        HEADER_VARY,
        aidp_gateway_base::models::constants::static_ui::HEADER_ACCEPT_ENCODING,
    ));
    if let Some(encoding) = encoding {
        r.add_header(hdr(
            aidp_gateway_base::models::constants::static_ui::HEADER_CONTENT_ENCODING,
            encoding.token(),
        ));
    }
    send_with(req, r, cors);
}

fn send_asset(
    req: Request,
    asset: aidp_integrations::models::github_asset::GithubAsset,
    cors: Vec<Header>,
) {
    let mut r = Response::from_data(asset.bytes).with_status_code(StatusCode(STATUS_OK));
    r.add_header(hdr(CONTENT_TYPE, &asset.content_type));
    r.add_header(hdr(HEADER_CACHE_CONTROL, CACHE_PRIVATE_DAY));
    r.add_header(hdr(HEADER_CONTENT_SECURITY_POLICY, CSP_SANDBOX));
    r.add_header(hdr(HEADER_CONTENT_TYPE_OPTIONS, NOSNIFF));
    send_with(req, r, cors);
}

/// Serves a file of the web UI, a single byte range of it when asked.
fn send_static(req: Request, file: crate::models::static_file::StaticFile, cors: Vec<Header>) {
    use crate::models::constants::session_media::*;
    use crate::session_media::{parse_range, RangeSpan};
    use aidp_gateway_base::models::constants::http_status::{
        STATUS_PARTIAL_CONTENT, STATUS_RANGE_NOT_SATISFIABLE,
    };
    let total = file.bytes.len() as u64;
    let span = if file.content_encoding.is_none() {
        parse_range(&header_value(&req, "Range"), total)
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
    r.add_header(hdr("Accept-Ranges", ACCEPT_RANGES_BYTES));
    if let Some(value) = content_range {
        r.add_header(hdr("Content-Range", &value));
    }
    if let Some(value) = &file.content_disposition {
        r.add_header(hdr("Content-Disposition", value));
    }
    r.add_header(hdr(CONTENT_TYPE, file.content_type));
    r.add_header(hdr(HEADER_CACHE_CONTROL, file.cache_control));
    r.add_header(hdr(HEADER_CONTENT_TYPE_OPTIONS, NOSNIFF));
    if let Some(policy) = file.content_security_policy {
        r.add_header(hdr(HEADER_CONTENT_SECURITY_POLICY, policy));
    }
    r.add_header(hdr(
        HEADER_VARY,
        aidp_gateway_base::models::constants::static_ui::HEADER_ACCEPT_ENCODING,
    ));
    if let Some(encoding) = file.content_encoding {
        r.add_header(hdr(
            aidp_gateway_base::models::constants::static_ui::HEADER_CONTENT_ENCODING,
            encoding.token(),
        ));
    }
    send_with(req, r, cors);
}

/// Holds a stream slot instead of a request slot for as long as the event stream lasts.
fn send_stream(
    app: &App,
    req: Request,
    reader: Box<dyn Read + Send + 'static>,
    cors: Vec<Header>,
    slot: CounterSlot,
) {
    let stream_ceiling = aidp_core::settings::current().gateway.max_open_streams();
    let Some(_stream_slot) = CounterSlot::try_acquire(&app.open_streams, stream_ceiling) else {
        drop(reader);
        drop(slot);
        refuse_unavailable(req, TOO_MANY_STREAMS_MESSAGE);
        return;
    };
    drop(slot);
    let mut headers = vec![
        hdr(CONTENT_TYPE, EVENT_STREAM),
        hdr(HEADER_CACHE_CONTROL, CACHE_NO_CACHE),
    ];
    headers.extend(cors);
    let r = Response::new(StatusCode(STATUS_OK), headers, reader, None, None);
    let _ = req.respond(r);
}

/// True for `POST /api/gateway/shutdown`.
fn is_shutdown_route(method: &Method, segs: &[&str]) -> bool {
    *method == Method::Post && segs == ["gateway", "shutdown"]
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
    let deadline = aidp_gateway_base::swr_cache::deadline_after(grace);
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

impl ChanReader {
    fn new(rx: Receiver<Vec<u8>>) -> Self {
        ChanReader {
            rx,
            buf: Vec::new(),
            pos: 0,
        }
    }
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

/// Resolves the configured vault, answering `503` when there is none, then opens the
/// ticket store. A macro because it must `return` out of `route()`.
macro_rules! ticket_store_or_503 {
    ($app:expr) => {{
        let Some(vault) = $app.vault_root.as_deref() else {
            return Ok(err(STATUS_UNAVAILABLE, NO_VAULT_MESSAGE));
        };
        TicketStore::open(vault)?
    }};
}
use ticket_store_or_503;

/// The files below `root`, the checkout of a session or of a project; `missing` when there is none.
fn workspace_files(
    root: Option<String>,
    missing: &str,
    q: &HashMap<String, String>,
) -> anyhow::Result<Reply> {
    use crate::models::constants::session_files::DEFAULT_FILE_LIMIT;
    let Some(root) = root else {
        return Ok(err(STATUS_NOT_FOUND, missing));
    };
    let list = crate::session_files::list_workspace_files(
        Path::new(&root),
        text_param(q, "q").as_deref(),
        number_param(q, QUERY_LIMIT, DEFAULT_FILE_LIMIT),
    );
    Ok(Reply::Json(STATUS_OK, serde_json::to_value(list)?))
}

/// A query parameter that is present and not empty.
fn text_param(q: &HashMap<String, String>, key: &str) -> Option<String> {
    q.get(key).cloned().filter(|value| !value.is_empty())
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
                .and_then(|engine| {
                    aidp_gateway_flows::flows::http_routes::handle(engine, m, path, q, body)
                })
                .map(Reply::from)
        })
        .or_else(|| crate::ci_tests::handle(app, m, path).map(Reply::from))
        .or_else(|| crate::update_routes::handle(app, m, path, body, creds.peer).map(Reply::from))
        .or_else(|| {
            crate::provider_settings::handle(app, m, path, body, creds.peer).map(Reply::from)
        })
        .or_else(|| aidp_gateway_sessions::general_settings::handle(m, path, body).map(Reply::from))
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
        .or_else(|| {
            aidp_gateway_runs::native_runs::http_routes::handle(runs, m, path, body)
                .map(Reply::from)
        })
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
    let names = api_segments(path);
    let segs: Vec<&str> = names.iter().map(String::as_str).collect();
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
            | aidp_gateway_base::routes::EXTERNAL_SESSIONS_SEGMENT
            | aidp_gateway_base::routes::CLAUDE_SESSIONS_SEGMENT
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
            | aidp_gateway_base::models::constants::mcp_configuration::RUNTIME_SEGMENT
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

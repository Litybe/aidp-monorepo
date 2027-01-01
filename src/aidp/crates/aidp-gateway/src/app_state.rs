//! The services every route module shares, and the access rule two of them apply.

use crate::automations::AutomationEngine;
use crate::presets::Presets;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::SessionManager;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;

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
    pub pr_status: Arc<aidp_gateway_flows::prs::PrStatusCache>,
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
    /// `None` when no vault is configured.
    pub vault_root: Option<PathBuf>,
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
    /// send headers. Consumed on first use, valid for a short lifetime.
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
    pub flows: Option<Arc<aidp_gateway_flows::flows::FlowEngine>>,
    /// Executor of native runs served under `/api/runs`.
    pub native_runs: Arc<aidp_gateway_runs::native_runs::NativeRunManager>,
    /// Chooses between a native run and a legacy session for every template launch.
    pub launcher: Arc<aidp_gateway_runs::launcher::RunLauncher>,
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

//! The daemon side of the GitHub ticket source: `POST /api/tickets/sync?source=github`, the
//! periodic sync (`github.sync_minutes`) and the write-back of the `aidp:*` state labels that
//! follows every dispatcher tick (plan §3.2, G1 and G2).
//!
//! Every `gh` call runs on a background thread, never inside the dispatcher's tick lock.

use crate::models::enums::sync_outcome::SyncOutcome;
use crate::models::enums::ticket_sync_error::TicketSyncError;
use crate::models::pass_guard::PassGuard;
use crate::models::ticket_view::TicketView;
use aidp_integrations::github_issues::GhIssuePort;
use aidp_tickets::github_sync::{self, SyncOptions};
use aidp_tickets::links;
use aidp_tickets::model::{Source, Ticket};
use aidp_tickets::models::constants::github::SOURCE_GITHUB;
use aidp_tickets::models::github_port::GithubPort;
use aidp_tickets::store::{or_warn, TicketStore};
use aidp_util::sync::lock;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// One background pass at a time.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// When the last periodic pull ended.
static LAST_PULL: Mutex<Option<Instant>> = Mutex::new(None);

/// Per vault, the write time of the latest mirror whose label was pushed: later writes are pending.
/// Mirrored in the `meta` row [`META_PUSH_WATERMARK`] so a restart does not push everything again.
static PUSH_WATERMARKS: Mutex<Option<HashMap<PathBuf, i64>>> = Mutex::new(None);

/// Per vault, how many push passes failed in a row and when the next one may start.
static PUSH_BACKOFFS: Mutex<Option<HashMap<PathBuf, (u32, Instant)>>> = Mutex::new(None);

/// `meta` row holding the push watermark, in epoch milliseconds.
const META_PUSH_WATERMARK: &str = "tickets.push_watermark";
/// Wait after the first failed push pass; it doubles with each further failure.
const PUSH_BACKOFF_BASE: Duration = Duration::from_secs(30);
/// Longest wait between two push passes while they keep failing.
const PUSH_BACKOFF_CAP: Duration = Duration::from_secs(3600);

fn watermark_of(store: &TicketStore) -> Option<i64> {
    let vault_root = store.vault_root();
    let known = lock(&PUSH_WATERMARKS)
        .as_ref()
        .and_then(|marks| marks.get(vault_root).copied());
    if known.is_some() {
        return known;
    }
    let stored = store
        .database()
        .read(|connection| Ok(aidp_state::meta::meta_get(connection, META_PUSH_WATERMARK)?))
        .ok()
        .flatten()
        .and_then(|text| text.parse::<i64>().ok());
    if let Some(mark) = stored {
        remember_watermark(vault_root, mark);
    }
    stored
}

fn remember_watermark(vault_root: &Path, at_ms: i64) {
    lock(&PUSH_WATERMARKS)
        .get_or_insert_with(HashMap::new)
        .insert(vault_root.to_path_buf(), at_ms);
}

fn set_watermark(store: &TicketStore, at_ms: i64) {
    remember_watermark(store.vault_root(), at_ms);
    let stored = store.database().write(|transaction| {
        Ok(aidp_state::meta::meta_set(
            transaction,
            META_PUSH_WATERMARK,
            &at_ms.to_string(),
        )?)
    });
    if let Err(error) = stored {
        tracing::warn!(%error, "the push watermark was not stored");
    }
}

/// How long to wait after `failures` failed push passes in a row.
fn backoff_after(failures: u32) -> Duration {
    PUSH_BACKOFF_BASE
        .saturating_mul(2u32.saturating_pow(failures.saturating_sub(1)))
        .min(PUSH_BACKOFF_CAP)
}

fn record_push_result(vault_root: &Path, succeeded: bool, now: Instant) {
    let mut backoffs = lock(&PUSH_BACKOFFS);
    let map = backoffs.get_or_insert_with(HashMap::new);
    if succeeded {
        map.remove(vault_root);
        return;
    }
    let failures = map.get(vault_root).map_or(0, |(count, _)| *count) + 1;
    map.insert(
        vault_root.to_path_buf(),
        (failures, now + backoff_after(failures)),
    );
}

fn backing_off(vault_root: &Path, now: Instant) -> bool {
    lock(&PUSH_BACKOFFS)
        .as_ref()
        .and_then(|map| map.get(vault_root))
        .is_some_and(|(_, retry_at)| *retry_at > now)
}

/// Whether a mirror changed since the last pushed write and no failed pass is still backing off.
fn push_wanted(store: &TicketStore, now: Instant) -> bool {
    if backing_off(store.vault_root(), now) {
        return false;
    }
    match watermark_of(store) {
        None => true,
        Some(mark) => or_warn(store.latest_update_since(Source::Github, mark)).is_some(),
    }
}

/// The query of `POST /api/tickets/sync`.
#[derive(Debug, Clone, Default)]
pub struct SyncRequest {
    pub source: Option<String>,
    pub repo: Option<String>,
    pub limit: Option<u32>,
    pub dry_run: bool,
}

/// A refusal the HTTP layer turns into a 400.
#[derive(Debug)]
pub struct SyncRefused(pub String);

impl std::fmt::Display for SyncRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SyncRefused {}

/// Runs a sync now, on the calling thread, over `port`, and returns the report as JSON.
pub fn run(
    store: &TicketStore,
    port: &dyn GithubPort,
    request: &SyncRequest,
) -> anyhow::Result<Value> {
    if request
        .source
        .as_deref()
        .is_some_and(|source| !source.eq_ignore_ascii_case(SOURCE_GITHUB))
    {
        return Err(SyncRefused("unknown ticket source (only `github`)".to_string()).into());
    }
    if aidp_core::offline::is_offline() {
        return Err(SyncRefused(aidp_core::models::constants::offline::REFUSAL.to_string()).into());
    }
    if request.repo.is_none() && store.config().github.repos.is_empty() {
        return Err(SyncRefused("no GitHub repository configured: set `github.repos` in config.yaml of the state directory".to_string()).into());
    }
    let report = github_sync::sync(
        store,
        port,
        &SyncOptions {
            dry_run: request.dry_run,
            repo: request.repo.clone(),
            limit: request.limit,
        },
    )?;
    Ok(serde_json::to_value(report)?)
}

/// `POST /api/tickets/sync` over the real `gh`.
pub fn handle(store: &TicketStore, request: &SyncRequest) -> anyhow::Result<Value> {
    run(store, &GhIssuePort::new(), request)
}

/// The view of `ticket` from its own fields; [`crate::ticket_links`] and
/// [`crate::ticket_flow_summary`] add what other tickets and flows say of it.
pub fn ticket_view(ticket: &Ticket) -> TicketView<'_> {
    let meta = ticket.github.as_ref();
    TicketView {
        ticket,
        github_number: meta.map(|m| m.number),
        url: meta.map(|m| m.url.as_str()),
        phase: ticket.autopilot.phase().as_str(),
        branch: ticket.autopilot.branch.as_deref(),
        route_when_none: ticket.route.as_deref(),
        milestone_when_none: ticket.milestone.as_ref(),
        parent: links::parent_of(ticket),
        blocked_by: Vec::new(),
        links: &ticket.autopilot.links,
        children: None,
        detail_purged: false,
        flow_summary: None,
    }
}

/// Called by every dispatcher tick: starts, on a background thread, the periodic pull when it is
/// due and the label write-back when a mirror changed since the last push. No repository
/// configured, or nothing to pull or push: no thread, no write, one indexed aggregate at most.
pub fn after_tick(store: &TicketStore) {
    if aidp_core::offline::is_offline() {
        return;
    }
    let cfg = &store.config().github;
    if cfg.repos.is_empty() {
        return;
    }
    let pull_due = cfg.sync_minutes > 0 && {
        let last = lock(&LAST_PULL);
        last.is_none_or(|at| at.elapsed() >= Duration::from_secs(u64::from(cfg.sync_minutes) * 60))
    };
    let push_due = push_wanted(store, Instant::now());
    if !pull_due && !push_due {
        return;
    }
    let Some(guard) = PassGuard::claim(&RUNNING) else {
        return;
    };
    let vault = PathBuf::from(store.vault_root());
    std::thread::spawn(move || {
        let _guard = guard;
        match background_pass(&vault, &GhIssuePort::new(), pull_due) {
            Err(error) => tracing::warn!(%error, "ticket sync pass failed"),
            Ok(SyncOutcome::Pushed { errors, .. }) if !errors.is_empty() => {
                tracing::warn!(?errors, "ticket labels not written back to GitHub");
            }
            Ok(_) => {}
        }
    });
}

/// The body of the background thread: the pull when due, then the write-back.
pub fn background_pass(
    vault_root: &Path,
    port: &dyn GithubPort,
    pull: bool,
) -> Result<SyncOutcome, TicketSyncError> {
    if aidp_core::offline::is_offline() {
        return Ok(SyncOutcome::Offline);
    }
    let store = TicketStore::open(vault_root).map_err(TicketSyncError::Open)?;
    if pull {
        let result = github_sync::sync(&store, port, &SyncOptions::default());
        *lock(&LAST_PULL) = Some(Instant::now());
        return result
            .map(SyncOutcome::Synced)
            .map_err(TicketSyncError::Sync);
    }
    let since = watermark_of(&store);
    let latest = or_warn(store.latest_update_since(Source::Github, since.unwrap_or(-1)));
    let (pushed, errors) = github_sync::push_configured_labels_since(&store, port, since);
    record_push_result(vault_root, errors.is_empty(), Instant::now());
    if errors.is_empty() {
        set_watermark(&store, latest.or(since).unwrap_or_default());
    }
    Ok(SyncOutcome::Pushed { pushed, errors })
}

#[cfg(test)]
#[path = "../tests/unit/ticket_sync_tests.rs"]
mod tests;

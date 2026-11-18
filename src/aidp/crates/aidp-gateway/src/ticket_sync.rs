//! The daemon side of the GitHub ticket source: `POST /api/tickets/sync?source=github`, the
//! periodic sync (`github.sync_minutes`) and the write-back of the `aidp:*` state labels that
//! follows every dispatcher tick (plan §3.2, G1 and G2).
//!
//! Every `gh` call runs on a background thread, never inside the dispatcher's tick lock.

use aidp_integrations::github_issues::GhIssuePort;
use aidp_tickets::github_sync::{self, SyncOptions};
use aidp_tickets::model::Source;
use aidp_tickets::models::github_port::GithubPort;
use aidp_tickets::store::TicketStore;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The only ticket source that exists.
pub const SOURCE_GITHUB: &str = "github";

const REFUSED_SOURCE: &str = "unknown ticket source (only `github`)";
const NO_REPOS: &str =
    "no GitHub repository configured: set `github.repos` in config.yaml of the state directory";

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
    let known = PUSH_WATERMARKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|marks| marks.get(vault_root).copied());
    if known.is_some() {
        return known;
    }
    let stored = store
        .database()
        .read(|connection| {
            Ok(aidp_tickets::state_access::meta_get(
                connection,
                META_PUSH_WATERMARK,
            )?)
        })
        .ok()
        .flatten()
        .and_then(|text| text.parse::<i64>().ok());
    if let Some(mark) = stored {
        remember_watermark(vault_root, mark);
    }
    stored
}

fn remember_watermark(vault_root: &Path, at_ms: i64) {
    PUSH_WATERMARKS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(vault_root.to_path_buf(), at_ms);
}

fn set_watermark(store: &TicketStore, at_ms: i64) {
    remember_watermark(store.vault_root(), at_ms);
    let stored = store.database().write(|transaction| {
        Ok(aidp_tickets::state_access::meta_set(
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
    let mut backoffs = PUSH_BACKOFFS.lock().unwrap_or_else(|e| e.into_inner());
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
    PUSH_BACKOFFS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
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
        Some(mark) => store.latest_update_since(Source::Github, mark).is_some(),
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
        return Err(SyncRefused(REFUSED_SOURCE.to_string()).into());
    }
    if aidp_core::offline::is_offline() {
        return Err(SyncRefused(aidp_core::models::constants::offline::REFUSAL.to_string()).into());
    }
    if request.repo.is_none() && store.config().github.repos.is_empty() {
        return Err(SyncRefused(NO_REPOS.to_string()).into());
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

/// A ticket as the API shows it: its frontmatter, plus `githubNumber` and `url` for a mirror
/// (`labels`, `milestone`, `route` and `flow` are frontmatter fields already).
pub fn ticket_view(ticket: &aidp_tickets::model::Ticket) -> Value {
    let mut value = serde_json::to_value(ticket).unwrap_or(Value::Null);
    if let Some(object) = value.as_object_mut() {
        let meta = ticket.github.as_ref();
        object.insert(
            "githubNumber".to_string(),
            meta.map_or(Value::Null, |m| json!(m.number)),
        );
        object.insert(
            "url".to_string(),
            meta.map_or(Value::Null, |m| json!(m.url)),
        );
        object.insert(
            "phase".to_string(),
            json!(ticket.autopilot.phase().as_str()),
        );
        object.insert("branch".to_string(), json!(ticket.autopilot.branch));
        object.insert("route".to_string(), json!(ticket.route));
        object.insert("milestone".to_string(), json!(ticket.milestone));
        object.insert("labels".to_string(), json!(ticket.labels));
    }
    value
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
        let last = LAST_PULL.lock().unwrap_or_else(|e| e.into_inner());
        last.is_none_or(|at| at.elapsed() >= Duration::from_secs(u64::from(cfg.sync_minutes) * 60))
    };
    let push_due = push_wanted(store, Instant::now());
    if !pull_due && !push_due {
        return;
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let vault = PathBuf::from(store.vault_root());
    std::thread::spawn(move || {
        let port = Arc::new(GhIssuePort::new());
        background_pass(&vault, port.as_ref(), pull_due);
        RUNNING.store(false, Ordering::SeqCst);
    });
}

/// The body of the background thread: the pull when due, then the write-back.
pub fn background_pass(vault_root: &Path, port: &dyn GithubPort, pull: bool) -> Value {
    if aidp_core::offline::is_offline() {
        return json!({ "offline": true });
    }
    let Ok(store) = TicketStore::open(vault_root) else {
        return json!({ "error": "cannot open the ticket store" });
    };
    if pull {
        let result = github_sync::sync(&store, port, &SyncOptions::default());
        *LAST_PULL.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        return match result {
            Ok(report) => json!({ "sync": report }),
            Err(e) => json!({ "error": format!("{e:#}") }),
        };
    }
    let since = watermark_of(&store);
    let latest = store.latest_update_since(Source::Github, since.unwrap_or(-1));
    let (pushed, errors) = github_sync::push_configured_labels_since(&store, port, since);
    record_push_result(vault_root, errors.is_empty(), Instant::now());
    if errors.is_empty() {
        set_watermark(&store, latest.or(since).unwrap_or_default());
    }
    json!({ "labelsPushed": pushed, "errors": errors })
}

#[cfg(test)]
#[path = "../tests/unit/ticket_sync_tests.rs"]
mod tests;

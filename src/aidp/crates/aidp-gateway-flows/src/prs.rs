//! Pull-request status served by the daemon: a short-lived cache in front of
//! `aidp_integrations::pr`, invalidated by webhooks, plus the two route handlers.

use crate::bus::Bus;
use crate::models::enums::pr_refusal_reason::PrRefusalReason;
use crate::models::enums::ApiStatus;
use crate::models::ApiError;
use crate::swr_cache::SwrCache;
use aidp_api_types::{SessionCi, SessionGit, SessionPr, SessionPrChecks};
use aidp_core::clock::Clock;
use aidp_core::models::enums::HasErrorKind;
use aidp_core::process_runner::ProcessRunner;
use aidp_core::settings::current;
use aidp_core::tool_client::ToolClient;
use aidp_core::DomainError;
use aidp_integrations::gh::{in_dir, pr_resolve_checked, repo_slug};
use aidp_integrations::models::constants::branch::{FEATURE_BRANCH_PREFIX, FIX_BRANCH_PREFIX};
use aidp_integrations::pr::{
    conclusion_outcome, entry_outcome, fetch_branch_rules, pr_status_with_rules, BranchRules,
    CheckConclusion, CheckOutcome,
};
use aidp_integrations::IntegrationError;
use aidp_tickets::model::{Status, Ticket};
use aidp_util::pr_reference::pr_reference;
use aidp_util::sync::lock;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const PR_STATUS_EVENT: &str = "pr.status";
pub const NO_PR_REASON_PREFIX: &str = "no pull request for ";
pub const TICKET_BRANCH_PREFIX: &str = FEATURE_BRANCH_PREFIX;
/// Every branch prefix a ticket's work can use, the default one first.
pub const TICKET_BRANCH_PREFIXES: [&str; 2] = [TICKET_BRANCH_PREFIX, FIX_BRANCH_PREFIX];

const EVENT_PULL_REQUEST: &str = "pull_request";
const EVENT_PULL_REQUEST_REVIEW: &str = "pull_request_review";
const EVENT_PULL_REQUEST_REVIEW_COMMENT: &str = "pull_request_review_comment";
const EVENT_PULL_REQUEST_REVIEW_THREAD: &str = "pull_request_review_thread";
const EVENT_ISSUE_COMMENT: &str = "issue_comment";
const KEY_ISSUE: &str = "issue";
const CI_UNKNOWN: &str = "unknown";
const EVENT_CHECK_RUN: &str = "check_run";
const EVENT_CHECK_SUITE: &str = "check_suite";
const KEY_REPOSITORY: &str = "repository";
const KEY_FULL_NAME: &str = "full_name";
const KEY_NUMBER: &str = "number";
const KEY_PULL_REQUESTS: &str = "pull_requests";
const KEY_REPO: &str = "repo";
const KEY_SHA: &str = "sha";
const KEY_HEAD: &str = "head";
const EVENT_STATUS: &str = "status";
const KEY_REASON: &str = "reason";
const URL_SEPARATOR: char = '/';
/// How long a failed branch lookup (`gh` absent, unauthenticated, offline) answers `None` without rerunning `gh`.
const BRANCH_FAILURE_TTL_MS: i64 = 60_000;
const MAX_BRANCH_FAILURES: usize = 256;
/// How long a ticket found without a pull request stays remembered before probing `gh` again.
const NO_TICKET_PR_TTL_MS: i64 = 300_000;
const MAX_NO_TICKET_PRS: usize = 256;
/// What `git rev-parse --abbrev-ref HEAD` prints on a detached head.
const GH_RUN_FIELDS: &str = "name,status,conclusion,url,headSha";
const GH_RUN_LIMIT: &str = "30";
const DETACHED_HEAD: &str = "HEAD";

/// True when `branch` names no branch (detached head), so no pull request can be asked.
pub fn is_detached_head(branch: &str) -> bool {
    branch == DETACHED_HEAD
}

/// A failed route: the status/message pair plus an optional machine-read reason.
#[derive(Debug)]
pub struct PrRouteError {
    pub error: ApiError,
    pub reason: Option<PrRefusalReason>,
}

impl PrRouteError {
    /// A refused route: `status` and `message`, without a machine-read reason.
    pub fn refused(status: ApiStatus, message: impl ToString) -> Self {
        ApiError::new(status, message).into()
    }

    /// The same error with the refusal reason a client reads.
    pub fn because(mut self, reason: PrRefusalReason) -> Self {
        self.reason = Some(reason);
        self
    }

    /// A local store that could not be written.
    pub fn store(error: impl ToString) -> Self {
        Self::refused(ApiStatus::Io, error)
    }

    pub fn status(&self) -> u16 {
        self.error.status.status()
    }

    pub fn body(&self) -> Value {
        let mut body = self.error.body();
        if let Some(reason) = self.reason {
            body[KEY_REASON] = json!(reason);
        }
        body
    }
}

impl From<ApiError> for PrRouteError {
    fn from(error: ApiError) -> Self {
        PrRouteError {
            error,
            reason: None,
        }
    }
}

impl From<IntegrationError> for PrRouteError {
    fn from(error: IntegrationError) -> Self {
        Self::refused(error.kind().into(), error)
    }
}

impl From<serde_json::Error> for PrRouteError {
    fn from(error: serde_json::Error) -> Self {
        Self::refused(ApiStatus::Internal, error)
    }
}

type StatusKey = (String, u64);
type TicketPrKey = (PathBuf, String);

/// Statuses (short TTL) and branch rules (long TTL), time read from the injected clock.
pub struct PrStatusCache {
    clock: Box<dyn Clock>,
    statuses: Mutex<HashMap<StatusKey, (Value, i64)>>,
    rules: Mutex<HashMap<String, (BranchRules, i64)>>,
    ticket_prs: SwrCache<TicketPrKey, Option<Value>>,
    branch_prs: SwrCache<TicketPrKey, Option<Value>>,
    branch_ci: SwrCache<TicketPrKey, SessionCi>,
    branch_failures: Mutex<HashMap<TicketPrKey, i64>>,
    no_ticket_prs: Mutex<HashMap<TicketPrKey, i64>>,
    no_ticket_pr_generation: AtomicU64,
}

impl PrStatusCache {
    pub fn new(clock: Box<dyn Clock>) -> Self {
        PrStatusCache {
            clock,
            statuses: Mutex::new(HashMap::new()),
            rules: Mutex::new(HashMap::new()),
            ticket_prs: SwrCache::live(|| current().caches.ticket_pr_ttl()),
            branch_prs: SwrCache::live(|| current().caches.ticket_pr_ttl()),
            branch_ci: SwrCache::live(|| current().caches.ticket_pr_ttl()),
            branch_failures: Mutex::new(HashMap::new()),
            no_ticket_prs: Mutex::new(HashMap::new()),
            no_ticket_pr_generation: AtomicU64::new(0),
        }
    }

    /// Current invalidation generation of the negative ticket-PR cache.
    pub fn ticket_pr_generation(&self) -> u64 {
        self.no_ticket_pr_generation.load(Ordering::SeqCst)
    }

    /// Remembers that `key` had no pull request now.
    pub fn note_ticket_lacks_pr(&self, key: TicketPrKey) {
        let generation = self.ticket_pr_generation();
        self.note_ticket_lacks_pr_if_current(key, generation);
    }

    /// Remembers `key` as lacking a PR only if no invalidation occurred since `generation`.
    pub fn note_ticket_lacks_pr_if_current(&self, key: TicketPrKey, generation: u64) {
        let mut missing = lock(&self.no_ticket_prs);
        if self.no_ticket_pr_generation.load(Ordering::SeqCst) != generation {
            return;
        }
        if missing.len() >= MAX_NO_TICKET_PRS {
            missing.clear();
        }
        missing.insert(key, self.clock.now_ms());
    }

    /// Forgets the cached absence of a pull request for `key`.
    pub fn clear_ticket_lacks_pr(&self, key: &TicketPrKey) {
        lock(&self.no_ticket_prs).remove(key);
    }

    /// True when `key` had no pull request less than the negative TTL ago.
    pub fn ticket_lacks_pr_recently(&self, key: &TicketPrKey) -> bool {
        lock(&self.no_ticket_prs)
            .get(key)
            .is_some_and(|checked_at| self.clock.now_ms() - checked_at < NO_TICKET_PR_TTL_MS)
    }

    /// Remembers that the lookup of `key` failed now.
    pub fn note_branch_failure(&self, key: TicketPrKey) {
        let mut failures = lock(&self.branch_failures);
        if failures.len() >= MAX_BRANCH_FAILURES {
            failures.clear();
        }
        failures.insert(key, self.clock.now_ms());
    }

    /// Forgets the failure of `key`.
    pub fn clear_branch_failure(&self, key: &TicketPrKey) {
        lock(&self.branch_failures).remove(key);
    }

    /// True when the lookup of `key` failed less than the failure TTL ago.
    pub fn branch_failed_recently(&self, key: &TicketPrKey) -> bool {
        lock(&self.branch_failures)
            .get(key)
            .is_some_and(|failed_at| self.clock.now_ms() - failed_at < BRANCH_FAILURE_TTL_MS)
    }

    /// A fresh cached status, else `fetch`'s result, stored. No lock is held during `fetch`.
    pub fn get(
        &self,
        repo: &str,
        number: u64,
        refresh: bool,
        fetch: impl FnOnce() -> Result<Value, IntegrationError>,
    ) -> Result<Value, IntegrationError> {
        let key = (repo.to_string(), number);
        let now = self.clock.now_ms();
        if !refresh {
            let cached = lock(&self.statuses).get(&key).cloned();
            if let Some((value, stored_at)) = cached {
                if now - stored_at < current().caches.pr_status_ttl_ms() {
                    return Ok(value);
                }
            }
        }
        let generation = self.ticket_pr_generation();
        let value = fetch()?;
        let mut statuses = lock(&self.statuses);
        if self.ticket_pr_generation() == generation {
            statuses.insert(key, (value.clone(), self.clock.now_ms()));
        }
        Ok(value)
    }

    /// Branch rules for `repo/base`, cached for an hour unless the read was degraded.
    pub fn rules(
        &self,
        repo: &str,
        base: &str,
        fetch: impl FnOnce() -> BranchRules,
    ) -> BranchRules {
        let key = format!("{repo}{URL_SEPARATOR}{base}");
        let now = self.clock.now_ms();
        let cached = lock(&self.rules).get(&key).copied();
        if let Some((rules, stored_at)) = cached {
            if now - stored_at < current().caches.pr_rules_ttl_ms() {
                return rules;
            }
        }
        let rules = fetch();
        if !rules.degraded {
            lock(&self.rules).insert(key, (rules, self.clock.now_ms()));
        }
        rules
    }

    /// Drops the cached status and tells subscribers the PR changed.
    pub fn invalidate(&self, bus: &Bus, repo: &str, number: u64) {
        self.no_ticket_pr_generation.fetch_add(1, Ordering::SeqCst);
        lock(&self.statuses).remove(&(repo.to_string(), number));
        lock(&self.no_ticket_prs).clear();
        self.ticket_prs.clear();
        self.branch_prs.clear();
        bus.emit(
            PR_STATUS_EVENT,
            json!({ KEY_REPO: repo, KEY_NUMBER: number }),
        );
    }

    /// Invalidates every cached PR of `repo` whose status head is `sha`.
    pub fn invalidate_by_sha(&self, bus: &Bus, repo: &str, sha: &str) {
        let numbers: Vec<u64> = lock(&self.statuses)
            .iter()
            .filter(|((cached_repo, _), (status, _))| {
                cached_repo == repo
                    && status
                        .get(KEY_HEAD)
                        .and_then(|head| head.get(KEY_SHA))
                        .and_then(Value::as_str)
                        == Some(sha)
            })
            .map(|((_, number), _)| *number)
            .collect();
        for number in numbers {
            self.invalidate(bus, repo, number);
        }
    }

    pub fn cached_count(&self) -> usize {
        lock(&self.statuses).len()
    }
}

fn pull_request_numbers(container: &Value) -> Vec<u64> {
    container
        .get(KEY_PULL_REQUESTS)
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|entry| entry.get(KEY_NUMBER).and_then(Value::as_u64))
                .collect()
        })
        .unwrap_or_default()
}

/// The `(repo, number)` pairs a webhook delivery concerns; empty for a `status` event or an unknown one.
/// A `status` event is resolved by commit through [`status_target_from_webhook`].
pub fn pr_targets_from_webhook(event: &str, body: &Value) -> Vec<(String, u64)> {
    let Some(repo) = body
        .get(KEY_REPOSITORY)
        .and_then(|repository| repository.get(KEY_FULL_NAME))
        .and_then(Value::as_str)
    else {
        return Vec::new();
    };
    let numbers = match event {
        EVENT_PULL_REQUEST
        | EVENT_PULL_REQUEST_REVIEW
        | EVENT_PULL_REQUEST_REVIEW_COMMENT
        | EVENT_PULL_REQUEST_REVIEW_THREAD => body
            .get(EVENT_PULL_REQUEST)
            .and_then(|pull_request| pull_request.get(KEY_NUMBER))
            .and_then(Value::as_u64)
            .or_else(|| body.get(KEY_NUMBER).and_then(Value::as_u64))
            .into_iter()
            .collect(),
        EVENT_CHECK_RUN | EVENT_CHECK_SUITE => body
            .get(event)
            .map(pull_request_numbers)
            .unwrap_or_default(),
        EVENT_ISSUE_COMMENT => body
            .get(KEY_ISSUE)
            .filter(|issue| issue.get(EVENT_PULL_REQUEST).is_some())
            .and_then(|issue| issue.get(KEY_NUMBER))
            .and_then(Value::as_u64)
            .into_iter()
            .collect(),
        _ => Vec::new(),
    };
    numbers
        .into_iter()
        .map(|number| (repo.to_string(), number))
        .collect()
}

/// The `(repo, sha)` a `status` webhook delivery concerns, if it is one.
pub fn status_target_from_webhook(event: &str, body: &Value) -> Option<(String, String)> {
    if event != EVENT_STATUS {
        return None;
    }
    let repo = body
        .get(KEY_REPOSITORY)
        .and_then(|repository| repository.get(KEY_FULL_NAME))
        .and_then(Value::as_str)?;
    let sha = body.get(KEY_SHA).and_then(Value::as_str)?;
    Some((repo.to_string(), sha.to_string()))
}

/// Status of one PR, through the cache.
pub fn handle_status(
    cache: &PrStatusCache,
    repo: &str,
    number: u64,
    refresh: bool,
) -> Result<Value, PrRouteError> {
    let value = cache.get(repo, number, refresh, || {
        let rules = |rules_repo: &str, base: &str| {
            cache.rules(rules_repo, base, || fetch_branch_rules(rules_repo, base))
        };
        let status = pr_status_with_rules(repo, number, &rules)?;
        serde_json::to_value(status).map_err(|error| IntegrationError::upstream(error.to_string()))
    })?;
    Ok(value)
}

fn no_pr_error(branch: &str) -> PrRouteError {
    PrRouteError::refused(
        ApiStatus::NotFound,
        format!("{NO_PR_REASON_PREFIX}{branch}"),
    )
    .because(PrRefusalReason::NoPullRequest)
}

fn resolve_branch_pr(project_dir: &Path, branch: &str) -> Result<Option<u64>, PrRouteError> {
    let resolved = in_dir(project_dir, || pr_resolve_checked(Some(branch), None));
    match resolved {
        Ok(found) => Ok(found.and_then(|pr| pr.get(KEY_NUMBER).and_then(Value::as_u64))),
        Err(IntegrationError::Domain(DomainError::NotFound(_))) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// The ticket key of a `feat/<KEY>` or `fix/<KEY>` branch, `None` for any other branch.
pub fn ticket_key_of_branch(branch: &str) -> Option<&str> {
    TICKET_BRANCH_PREFIXES
        .iter()
        .find_map(|prefix| branch.strip_prefix(prefix))
}

/// True when no work has started on `ticket`: no PR, no branch and no attempt yet.
fn is_pristine_unstarted(ticket: &Ticket) -> bool {
    matches!(ticket.status, Status::Todo | Status::Queued)
        && ticket.autopilot.pr.is_none()
        && ticket.autopilot.branch.is_none()
        && ticket.autopilot.attempts == 0
}

/// The number of the PR of `recorded_branch`, else `feat/<key>` or `fix/<key>`, in `project_dir`.
fn resolve_ticket_branch_pr(
    project_dir: &Path,
    key: &str,
    recorded_branch: Option<&str>,
) -> Result<Option<u64>, PrRouteError> {
    let known = recorded_branch.filter(|branch| !branch.is_empty());
    if let Some(branch) = known {
        if let Some(number) = resolve_branch_pr(project_dir, branch)? {
            return Ok(Some(number));
        }
    }
    for prefix in TICKET_BRANCH_PREFIXES {
        let candidate = format!("{prefix}{key}");
        if known == Some(candidate.as_str()) {
            continue;
        }
        if let Some(number) = resolve_branch_pr(project_dir, &candidate)? {
            return Ok(Some(number));
        }
    }
    Ok(None)
}

/// Status of a ticket's PR: `autopilot.pr` first, else the PR of its branch in `project_dir`.
pub fn handle_ticket_pr(
    cache: &PrStatusCache,
    ticket: &Ticket,
    key: &str,
    project_dir: &Path,
    refresh: bool,
) -> Result<Value, PrRouteError> {
    let branch = format!("{TICKET_BRANCH_PREFIX}{key}");
    let recorded = ticket.autopilot.pr.as_ref().and_then(|pr| {
        pr.number
            .or_else(|| pr_reference(&pr.url).map(|(_, number)| number))
    });
    let number = match recorded {
        Some(number) => number,
        None if !refresh && is_pristine_unstarted(ticket) => return Err(no_pr_error(&branch)),
        None => resolve_ticket_branch_pr(project_dir, key, ticket.autopilot.branch.as_deref())?
            .ok_or_else(|| no_pr_error(&branch))?,
    };
    let repo = in_dir(project_dir, || repo_slug(None)).ok_or_else(|| no_pr_error(&branch))?;
    handle_status(cache, &repo, number, refresh)
}

fn compute_ticket_pr(
    cache: &PrStatusCache,
    ticket: &Ticket,
    key: &str,
    project_dir: &Path,
    refresh: bool,
) -> Result<Option<Value>, PrRouteError> {
    match handle_ticket_pr(cache, ticket, key, project_dir, refresh) {
        Ok(status) => Ok(Some(status)),
        Err(error) if error.reason == Some(PrRefusalReason::NoPullRequest) => Ok(None),
        Err(error) => Err(error),
    }
}

/// [`handle_ticket_pr`] answered from a stale-while-revalidate cache: the last answer comes back
/// at once and is refreshed on a background thread, so a read never waits on `gh` once a ticket
/// is known. `refresh` reads again now. A ticket with no pull request is remembered too.
pub fn handle_ticket_pr_cached(
    cache: &Arc<PrStatusCache>,
    ticket: &Ticket,
    key: &str,
    project_dir: &Path,
    refresh: bool,
) -> Result<Value, PrRouteError> {
    let branch = format!("{TICKET_BRANCH_PREFIX}{key}");
    if !refresh && is_pristine_unstarted(ticket) {
        return Err(no_pr_error(&branch));
    }
    let slot = (project_dir.to_path_buf(), key.to_string());
    let has_recorded_pr = ticket.autopilot.pr.is_some();
    if refresh || has_recorded_pr {
        cache.clear_ticket_lacks_pr(&slot);
    } else if cache.ticket_lacks_pr_recently(&slot) {
        return Err(no_pr_error(&branch));
    }
    let (shared, owned_ticket, owned_key, owned_dir) = (
        Arc::clone(cache),
        ticket.clone(),
        key.to_string(),
        project_dir.to_path_buf(),
    );
    let computed = Arc::new(AtomicBool::new(false));
    let compute_ran = Arc::clone(&computed);
    let compute_slot = slot.clone();
    let compute = move || {
        compute_ran.store(true, Ordering::SeqCst);
        let generation = shared.ticket_pr_generation();
        let result = compute_ticket_pr(&shared, &owned_ticket, &owned_key, &owned_dir, refresh);
        match &result {
            Ok(Some(_)) => shared.clear_ticket_lacks_pr(&compute_slot),
            Ok(None) if owned_ticket.autopilot.pr.is_none() => {
                shared.note_ticket_lacks_pr_if_current(compute_slot.clone(), generation);
            }
            _ => {}
        }
        result
    };
    let found = if refresh {
        cache.ticket_prs.refresh(slot.clone(), compute)
    } else {
        cache.ticket_prs.get(slot.clone(), compute)
    }?;
    let found = match found {
        None if has_recorded_pr && !refresh && !computed.load(Ordering::SeqCst) => {
            cache.ticket_prs.refresh(slot, || {
                compute_ticket_pr(cache, ticket, key, project_dir, false)
            })?
        }
        other => other,
    };
    found.ok_or_else(|| no_pr_error(&branch))
}

/// Status of the PR of `branch` in `project_dir`, from a stale-while-revalidate cache (a read
/// never waits on `gh` once the branch is known); `None` when the branch has no PR.
pub fn handle_branch_pr_cached(
    cache: &Arc<PrStatusCache>,
    project_dir: &Path,
    branch: &str,
    refresh: bool,
) -> Result<Option<Value>, PrRouteError> {
    let slot = (project_dir.to_path_buf(), branch.to_string());
    let (shared, dir, name) = (
        Arc::clone(cache),
        project_dir.to_path_buf(),
        branch.to_string(),
    );
    let compute = move || {
        let Some(number) = resolve_branch_pr(&dir, &name)? else {
            return Ok(None);
        };
        let Some(repo) = in_dir(&dir, || repo_slug(None)) else {
            return Ok(None);
        };
        handle_status(&shared, &repo, number, refresh).map(Some)
    };
    if refresh {
        cache.clear_branch_failure(&slot);
    } else if cache.branch_failed_recently(&slot) {
        return Ok(None);
    }
    let result = if refresh {
        cache.branch_prs.refresh(slot.clone(), compute)
    } else {
        cache.branch_prs.get(slot.clone(), compute)
    };
    match &result {
        Ok(_) => cache.clear_branch_failure(&slot),
        Err(_) => cache.note_branch_failure(slot),
    }
    result
}

fn str_at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter()
        .try_fold(value, |node, key| node.get(key))?
        .as_str()
}

/// The light session-header view of a serialized `PrStatus`. A PR that is open and whose merge
/// gate fails is `blocked`, with the gate's reason.
pub fn session_pr_from_status(branch: &str, status: &Value) -> SessionPr {
    let text = |path: &[&str]| str_at(status, path).map(str::to_string);
    let runs: Vec<&Value> = status
        .get("checks")
        .and_then(|checks| checks.get("runs"))
        .and_then(Value::as_array)
        .map(|runs| runs.iter().collect())
        .unwrap_or_default();
    let state = text(&["state"]).unwrap_or_default();
    let gate_ok = status
        .get("gate")
        .and_then(|gate| gate.get("ok"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let blocked = state == "open" && !gate_ok;
    SessionPr {
        branch: branch.to_string(),
        number: status
            .get(KEY_NUMBER)
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
        url: text(&["url"]),
        title: text(&["title"]),
        state,
        is_draft: status
            .get("isDraft")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        checks: SessionPrChecks {
            verdict: text(&["checks", "verdict"]).unwrap_or_else(|| "none".to_string()),
            failed: runs
                .iter()
                .filter(|run| entry_outcome(run) == CheckOutcome::Fail)
                .filter_map(|run| str_at(run, &["name"]).map(str::to_string))
                .collect(),
            pending: runs
                .iter()
                .filter(|run| entry_outcome(run) == CheckOutcome::Waiting)
                .count() as u32,
        },
        mergeable: text(&["mergeable"]).unwrap_or_default(),
        merge_state_status: text(&["mergeStateStatus"]).unwrap_or_default(),
        blocked,
        blocked_reason: if blocked {
            text(&["gate", "reason"])
        } else {
            None
        },
    }
}

/// PURE: CI of commit `sha` from `gh run list --json` output, newest run first. A re-run of the
/// same workflow replaces the older one; pending wins over failed, as for PR checks.
pub fn ci_from_runs(runs: &Value, sha: &str) -> SessionCi {
    let mut seen = std::collections::HashSet::new();
    let all: &[Value] = runs.as_array().map_or(&[], Vec::as_slice);
    let latest: Vec<&Value> = all
        .iter()
        .filter(|run| str_at(run, &["headSha"]) == Some(sha))
        .filter(|run| seen.insert(str_at(run, &["name"]).unwrap_or_default().to_string()))
        .collect();
    let upper = |run: &Value, key: &str| str_at(run, &[key]).unwrap_or_default().to_uppercase();
    let finished = |run: &Value| upper(run, "status") == "COMPLETED";
    let failed: Vec<String> = latest
        .iter()
        .filter(|run| {
            let conclusion: Option<CheckConclusion> =
                serde_json::from_value(Value::String(upper(run, "conclusion"))).ok();
            finished(run) && conclusion_outcome(conclusion) == CheckOutcome::Fail
        })
        .filter_map(|run| str_at(run, &["name"]).map(str::to_string))
        .collect();
    let pending = latest.iter().filter(|run| !finished(run)).count() as u32;
    let verdict = if latest.is_empty() {
        "none"
    } else if pending > 0 {
        "pending"
    } else if !failed.is_empty() {
        "failed"
    } else {
        "passed"
    };
    let url = latest
        .iter()
        .find(|run| !finished(run) || failed.iter().any(|n| str_at(run, &["name"]) == Some(n)))
        .or(latest.first())
        .and_then(|run| str_at(run, &["url"]).map(str::to_string));
    SessionCi {
        verdict: verdict.to_string(),
        failed,
        pending,
        url,
    }
}

/// The runs of `branch`; `None` when `gh` could not tell.
fn gh_runs(runner: &dyn ProcessRunner, dir: &Path, branch: &str) -> Option<Value> {
    ToolClient::gh(runner)
        .within(dir)
        .bytes(&[
            "run",
            "list",
            "--branch",
            branch,
            "--limit",
            GH_RUN_LIMIT,
            "--json",
            GH_RUN_FIELDS,
        ])
        .ok()
        .and_then(|reply| serde_json::from_slice(&reply).ok())
}

/// CI of the branch head from its runs; `unknown`, not cached, when they cannot be read.
fn ci_of_head(
    cache: &PrStatusCache,
    runner: Arc<dyn ProcessRunner>,
    cwd: &Path,
    branch: String,
    sha: String,
    refresh: bool,
) -> SessionCi {
    let unknown = || SessionCi {
        verdict: CI_UNKNOWN.to_string(),
        ..SessionCi::default()
    };
    let slot = (cwd.to_path_buf(), sha.clone());
    if refresh {
        cache.clear_branch_failure(&slot);
    } else if cache.branch_failed_recently(&slot) {
        return unknown();
    }
    let dir = cwd.to_path_buf();
    let compute = move || {
        gh_runs(runner.as_ref(), &dir, &branch)
            .map(|runs| ci_from_runs(&runs, &sha))
            .ok_or(())
    };
    let found = if refresh {
        cache.branch_ci.refresh(slot.clone(), compute)
    } else {
        cache.branch_ci.get(slot.clone(), compute)
    };
    found.unwrap_or_else(|()| {
        cache.note_branch_failure(slot);
        unknown()
    })
}

/// Branch, worktree, PR and CI of `cwd` for the session header. CI comes from the PR when there
/// is one, else from the runs of the branch head; both sit behind the stale-while-revalidate caches.
pub fn session_git(cache: &Arc<PrStatusCache>, cwd: &Path, refresh: bool) -> SessionGit {
    let (is_worktree, worktree_root) = crate::changes::worktree_info(cwd);
    let branch = crate::changes::current_branch(cwd).filter(|name| !is_detached_head(name));
    let mut git = SessionGit {
        branch: branch.clone(),
        is_worktree,
        worktree_root,
        ..SessionGit::default()
    };
    let Some(branch) = branch else {
        return git;
    };
    if let Some((behind, ahead)) = crate::changes::ahead_behind(cwd) {
        git.ahead = Some(ahead);
        git.behind = Some(behind);
    }
    git.pr = handle_branch_pr_cached(cache, cwd, &branch, refresh)
        .ok()
        .flatten()
        .map(|status| session_pr_from_status(&branch, &status));
    git.ci = match (&git.pr, crate::changes::head(cwd)) {
        (Some(pr), _) => Some(SessionCi {
            verdict: pr.checks.verdict.clone(),
            failed: pr.checks.failed.clone(),
            pending: pr.checks.pending,
            url: pr.url.clone(),
        }),
        (None, Some(sha)) => Some(ci_of_head(
            cache,
            aidp_core::host_runner::current(),
            cwd,
            branch,
            sha,
            refresh,
        )),
        (None, None) => None,
    };
    git
}

#[cfg(test)]
#[path = "tests/units/prs_tests.rs"]
mod tests;

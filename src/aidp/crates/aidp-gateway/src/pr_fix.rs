//! `POST /api/prs/fix`: starts an autonomous session that fixes the selected review threads.

use crate::app_state::App;
use crate::models::admitted_fix::AdmittedFix;
use crate::models::constants::pr_fix_limits::{TAIL_LINE_SEPARATOR, TRANSCRIPT_TAIL_BYTES};
use crate::models::constants::pr_fix_messages::{
    BAD_REPO_MESSAGE, BUSY_MESSAGE_PREFIX, SESSION_LIMIT_MESSAGE,
};
use crate::models::constants::pr_fix_permissions::PR_FIX_BASE_ALLOWED_TOOLS;
use crate::models::enums::pr_fix_phase::PrFixPhase;
use crate::models::enums::pr_fix_reply_check::PrFixReplyCheck;
use crate::models::fix_tracking::FixTracking;
use crate::models::fix_workspace::FixWorkspace;
use crate::models::pr_fix_ports::PrFixPorts;
use crate::models::pr_fix_pull::PrFixPull;
use crate::models::pr_fix_recipe_input::PrFixRecipeInput;
use crate::models::pr_fix_request::PrFixRequest;
use crate::models::pr_fix_response::PrFixResponse;
use crate::models::pr_fix_session_event::PrFixSessionEvent;
use crate::models::pr_fix_summary::PrFixSummary;
use crate::models::pr_fix_thread_input::PrFixThreadInput;
use crate::models::selection_point::SelectionPoint;
use crate::models::session_outcome::SessionOutcome;
use crate::models::started_session::StartedSession;
use crate::pr_fix_recipe::{load_recipe, parse_summary, render};
use crate::pr_fix_tracking::PrFixTrackings;
use aidp_agents::models::enums::permission_mode::PermissionMode;
use aidp_agents::models::enums::session_event_kind::SessionEventKind;
use aidp_agents::models::session_event_view::SessionEventView;
use aidp_core::clock::SystemClock;
use aidp_core::process_runner::ProcessRunner;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::http_api::NO_VAULT_MESSAGE;
use aidp_gateway_base::models::constants::pr_fix::PR_FIX_EVENT;
use aidp_gateway_base::models::constants::session_profile::AUTONOMOUS_ENABLED;
use aidp_gateway_base::models::enums::pr_refusal_reason::PrRefusalReason;
use aidp_gateway_base::models::enums::{
    api_status::ApiStatus, engine::Engine, origin_kind::OriginKind, queue_reason::QueueReason,
    workspace_kind::WorkspaceKind,
};
use aidp_gateway_base::models::pr_workspace_holder::PrWorkspaceHolder;
use aidp_gateway_base::models::worktree_create_request::WorktreeCreateRequest;
use aidp_gateway_base::models::worktree_create_response::WorktreeCreateResponse;
use aidp_gateway_base::models::worktree_pr_target::WorktreePrTarget;
use aidp_gateway_base::models::{origin::Origin, start_request::StartRequest};
use aidp_gateway_flows::prs::{ticket_key_of_branch, PrRouteError};
use aidp_gateway_runs::pr_workspace_holder;
use aidp_gateway_sessions::worktrees::{self, EnsureError};
use aidp_integrations::branch_key::ticket_key_from_branch;
use aidp_integrations::gh::pr_review_threads;
use aidp_integrations::models::pr_thread_mark::PrThreadMark;
use aidp_integrations::models::review_thread::ReviewThread;
use aidp_integrations::models::review_threads::ReviewThreads;
use aidp_integrations::pr::{pr_status, PrState};
use aidp_integrations::squad::lane::pr_key;
use aidp_integrations::IntegrationError;
use aidp_util::env::ALLOWED_PUSH_BRANCH_ENV;
use aidp_util::env::AUTONOMOUS_ENV;
use aidp_util::repo_slug::REPO_SEPARATOR;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tracing::warn;

/// Callback run once when a fix session ended.
pub type SessionEndCallback = Box<dyn FnOnce(SessionOutcome) + Send>;

/// Pause between worktree removal attempts, injectable so a test never waits.
pub type Sleeper = Arc<dyn Fn(Duration) + Send + Sync>;

/// GitHub reads made at click time, never served from the status cache.
pub trait PrFixGithub: Send + Sync {
    fn pull(&self, repo: &str, number: u64) -> Result<PrFixPull, IntegrationError>;

    /// The review-thread document of the PR, resolved threads included.
    fn threads(&self, repo: &str, number: u64) -> Result<ReviewThreads, IntegrationError>;
}

/// The session manager as the fix flow sees it.
pub trait PrFixHost: Send + Sync {
    /// Names what occupies the workspace, `None` when it is free.
    fn busy_holder(&self, workspace_key: &str) -> Option<String>;

    /// The directories the registered providers keep inside a worktree.
    fn workspace_dirs(&self) -> Vec<String>;

    /// Refuses a head branch the session may not be allowed to push.
    fn validate_push_branch(&self, branch: &str) -> Result<(), String>;

    fn start(&self, request: StartRequest) -> anyhow::Result<StartedSession>;

    /// `false`: the queued launch stays, and the caller follows it as a started session.
    fn cancel_queued(&self, queue_id: &str) -> bool;

    /// Runs `hook` once, when the session ended.
    fn on_end(&self, session_id: &str, hook: SessionEndCallback);
}

struct GhFixGithub;

impl PrFixGithub for GhFixGithub {
    fn pull(&self, repo: &str, number: u64) -> Result<PrFixPull, IntegrationError> {
        let status = pr_status(Some(repo), Some(number), None)?;
        Ok(PrFixPull {
            author: status.author,
            viewer: status.viewer,
            state: status.state,
            head_branch: status.head.name,
        })
    }

    fn threads(&self, repo: &str, number: u64) -> Result<ReviewThreads, IntegrationError> {
        pr_review_threads(Some(&number.to_string()), Some(repo), true)
            .map_err(|error| IntegrationError::upstream(error.to_string()))
    }
}

struct SessionsHost {
    sessions: Arc<aidp_gateway_sessions::sessions::SessionManager>,
}

impl PrFixHost for SessionsHost {
    fn busy_holder(&self, workspace_key: &str) -> Option<String> {
        self.sessions.workspace_holder(workspace_key)
    }

    fn workspace_dirs(&self) -> Vec<String> {
        self.sessions.workspace_dirs()
    }

    fn validate_push_branch(&self, branch: &str) -> Result<(), String> {
        self.sessions.validate_push_branch(branch)
    }

    fn start(&self, request: StartRequest) -> anyhow::Result<StartedSession> {
        let launch = self.sessions.start(request)?;
        let queued = match &launch {
            aidp_gateway_base::models::launch::Launch::Queued(entry) => {
                Some(entry.reason.unwrap_or(QueueReason::WorkspaceBusy))
            }
            aidp_gateway_base::models::launch::Launch::Started(_) => None,
        };
        Ok(StartedSession {
            id: launch.id().to_string(),
            queued,
        })
    }

    fn cancel_queued(&self, queue_id: &str) -> bool {
        self.sessions
            .withdraw_queued(queue_id)
            .unwrap_or_else(|error| {
                tracing::warn!(%error, "queued PR fix not withdrawn");
                false
            })
    }

    fn on_end(&self, session_id: &str, hook: SessionEndCallback) {
        let sessions = self.sessions.clone();
        let id = session_id.to_string();
        self.sessions.on_end(
            session_id,
            Box::new(move |record| {
                let succeeded = record.status
                    == aidp_gateway_base::models::enums::session_status::SessionStatus::Done;
                let error = (!succeeded).then(|| {
                    record
                        .last_text
                        .clone()
                        .unwrap_or_else(|| "the fix session did not finish".to_string())
                });
                hook(SessionOutcome {
                    succeeded,
                    error,
                    transcript_tail: transcript_tail(&sessions.events(&id)),
                });
            }),
        );
    }
}

/// The assistant text and turn results of a session, last `TRANSCRIPT_TAIL_BYTES` bytes at most.
pub fn transcript_tail(events: &[Value]) -> String {
    let mut pieces: Vec<&str> = Vec::new();
    for event in events.iter().map(SessionEventView) {
        let field = match event.kind() {
            Some(SessionEventKind::Text) => event.text(),
            Some(SessionEventKind::TurnEnd) => event.result(),
            _ => continue,
        };
        if let Some(text) = field {
            pieces.push(text);
        }
    }
    let joined = pieces.join(TAIL_LINE_SEPARATOR);
    let mut start = joined.len().saturating_sub(TRANSCRIPT_TAIL_BYTES);
    while !joined.is_char_boundary(start) {
        start += 1;
    }
    joined[start..].to_string()
}

fn not_mine() -> PrRouteError {
    PrRouteError::refused(
        ApiStatus::Forbidden,
        "the pull request is not authored by the current user",
    )
    .because(PrRefusalReason::NotMine)
}

fn is_authored_by_viewer(pull: &PrFixPull) -> bool {
    match (pull.author.as_deref(), pull.viewer.as_deref()) {
        (Some(author), Some(viewer)) => author.eq_ignore_ascii_case(viewer),
        _ => false,
    }
}

fn check_open(pull: &PrFixPull) -> Result<(), PrRouteError> {
    match pull.state {
        PrState::Open => Ok(()),
        PrState::Merged => Err(PrRouteError::refused(
            ApiStatus::Conflict,
            "the pull request is merged",
        )),
        _ => Err(PrRouteError::refused(
            ApiStatus::Conflict,
            "the pull request is closed",
        )),
    }
}

fn thread_input(thread: &ReviewThread) -> Option<PrFixThreadInput> {
    let diff_hunk = thread
        .comments
        .first()
        .and_then(|first| first.diff_hunk.clone())
        .unwrap_or_default();
    let conversation = thread
        .comments
        .iter()
        .map(|comment| {
            (
                comment
                    .author
                    .clone()
                    .unwrap_or_else(|| "unknown".to_string()),
                comment.body.clone().unwrap_or_default(),
            )
        })
        .collect();
    Some(PrFixThreadInput {
        id: thread.thread_id.clone()?,
        path: thread.path.clone().unwrap_or_default(),
        line: thread.line.and_then(|line| u64::try_from(line).ok()),
        diff_hunk,
        conversation,
    })
}

/// Comment count of each listed thread present in the document.
fn comment_counts(document: &ReviewThreads, ids: &[String]) -> BTreeMap<String, usize> {
    document
        .threads
        .iter()
        .filter_map(|thread| {
            let id = thread.thread_id.as_deref()?;
            ids.iter()
                .any(|chosen| chosen == id)
                .then(|| (id.to_string(), thread.comments.len()))
        })
        .collect()
}

/// Whether the thread gained a comment by `viewer` after `previous_count` comments.
fn has_new_reply_by(thread: &ReviewThread, previous_count: usize, viewer: &str) -> bool {
    thread.comments.iter().skip(previous_count).any(|comment| {
        comment
            .author
            .as_deref()
            .is_some_and(|author| author.eq_ignore_ascii_case(viewer))
    })
}

/// Chosen threads with no new comment by the PR author since the session started.
fn unanswered_threads(document: &ReviewThreads, tracking: &FixTracking) -> Vec<String> {
    tracking
        .threads
        .iter()
        .filter(|id| {
            let previous = tracking
                .comment_counts
                .get(*id)
                .copied()
                .unwrap_or_default();
            !document
                .threads
                .iter()
                .filter(|thread| thread.thread_id.as_ref() == Some(*id))
                .any(|thread| has_new_reply_by(thread, previous, &tracking.viewer))
        })
        .cloned()
        .collect()
}

/// Whether the listing holds only the first comments of the thread, so a later reply is unseen.
fn comments_truncated(document: &ReviewThreads, id: &str) -> bool {
    document
        .threads
        .iter()
        .filter(|thread| thread.thread_id.as_deref() == Some(id))
        .any(|thread| thread.comments_truncated)
}

/// Re-reads the threads on GitHub and names the chosen ones that got no reply from the author.
fn check_replies(
    github: &Arc<dyn PrFixGithub>,
    tracking: &FixTracking,
) -> (PrFixReplyCheck, Option<Vec<String>>) {
    match github.threads(&tracking.repo, tracking.number) {
        Ok(document) => {
            let (unknown, unanswered): (Vec<String>, Vec<String>) =
                unanswered_threads(&document, tracking)
                    .into_iter()
                    .partition(|id| comments_truncated(&document, id));
            if !unanswered.is_empty() {
                (PrFixReplyCheck::Unanswered, Some(unanswered))
            } else if !unknown.is_empty() {
                (PrFixReplyCheck::Unverified, None)
            } else {
                (PrFixReplyCheck::AllAnswered, None)
            }
        }
        Err(error) => {
            warn!("pr fix replies not verified: {error}");
            (PrFixReplyCheck::Unverified, None)
        }
    }
}

/// Splits the selected ids into the threads still open (in selection order) and the dropped ones.
fn split_selection(
    document: &ReviewThreads,
    selected: &[String],
) -> (Vec<PrFixThreadInput>, Vec<String>) {
    let mut open = Vec::new();
    let mut dropped = Vec::new();
    for id in selected {
        let found = document
            .threads
            .iter()
            .find(|thread| thread.thread_id.as_ref() == Some(id));
        let input = found
            .filter(|thread| !thread.is_resolved)
            .and_then(thread_input);
        match input {
            Some(thread)
                if !open
                    .iter()
                    .any(|kept: &PrFixThreadInput| kept.id == thread.id) =>
            {
                open.push(thread)
            }
            Some(_) => {}
            None => dropped.push(id.clone()),
        }
    }
    (open, dropped)
}

fn ensure_failure(error: EnsureError) -> PrRouteError {
    ApiError::from(error).into()
}

fn start_failure(error: anyhow::Error) -> PrRouteError {
    let api = ApiError::typed_or(&error, ApiStatus::Conflict);
    PrRouteError::refused(api.status, api.message)
}

/// The ticket worktree when the head is `feat|fix/<KEY>` and it has it checked out, else the PR's.
fn plan_workspace_for(
    runner: &dyn ProcessRunner,
    vault_root: &Path,
    project_path: &Path,
    number: u64,
    branch: &str,
) -> FixWorkspace {
    let ticket_key = ticket_key_from_branch(branch)
        .filter(|key| ticket_key_of_branch(branch) == Some(key.as_str()));
    if let Some(request) =
        ticket_key.and_then(|key| worktrees::ticket_path_request(vault_root, project_path, &key))
    {
        let path = request.path.clone().map(PathBuf::from).unwrap_or_default();
        if worktrees::current_branch(runner, &path).as_deref() == Some(branch) {
            return FixWorkspace {
                request,
                path,
                kind: WorkspaceKind::Ticket,
                owned: false,
            };
        }
    }
    let segment = aidp_core::vault::repo_segment(project_path);
    let path = worktrees::pr_worktree_path(vault_root, &segment, number);
    FixWorkspace {
        request: worktrees::path_workspace_request(&path),
        path,
        kind: WorkspaceKind::PrWorktree,
        owned: true,
    }
}

fn plan_workspace(ports: &PrFixPorts<'_>, number: u64, branch: &str) -> FixWorkspace {
    plan_workspace_for(
        ports.runner.as_ref(),
        ports.vault_root,
        Path::new(&ports.project.path),
        number,
        branch,
    )
}

/// Creates or refreshes `workspace` on `branch` when it is the PR's own worktree.
fn prepare_workspace(
    runner: &dyn ProcessRunner,
    workspace: &FixWorkspace,
    vault_root: &Path,
    project_path: &Path,
    number: u64,
    branch: &str,
) -> Result<(), EnsureError> {
    if workspace.owned {
        let segment = aidp_core::vault::repo_segment(project_path);
        worktrees::ensure_pr_worktree(runner, project_path, vault_root, &segment, number, branch)?;
    }
    Ok(())
}

/// The registered project of `repo` (`owner/name`) and the vault that holds its worktrees.
fn project_for_repo<'a>(
    app: &'a App,
    repo: &str,
) -> Result<(aidp_gateway_sessions::projects::Project, &'a Path), PrRouteError> {
    let (_, name) = repo
        .split_once(REPO_SEPARATOR)
        .ok_or_else(|| PrRouteError::refused(ApiStatus::BadRequest, BAD_REPO_MESSAGE))?;
    let project = app.projects.by_repo(name).ok_or_else(|| {
        PrRouteError::refused(
            ApiStatus::NotFound,
            format!("no registered project for repo {repo}"),
        )
    })?;
    let Some(vault) = app.vault_root.as_deref() else {
        return Err(PrRouteError::refused(ApiStatus::Config, NO_VAULT_MESSAGE));
    };
    Ok((project, vault))
}

/// Prepares the PR worktree requested by `POST /api/worktrees/create` with a `pr` target.
pub fn create_pr_worktree(
    app: &App,
    request: &WorktreeCreateRequest,
    pr: &WorktreePrTarget,
) -> Result<Value, PrRouteError> {
    let (project, vault) = project_for_repo(app, &pr.repo)?;
    let branch = request.branch.trim();
    let project_path = Path::new(&project.path);
    if !worktrees::is_valid_branch_name(&*aidp_core::host_runner::current(), project_path, branch) {
        return Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            format!("invalid branch name: {branch}"),
        ));
    }
    let workspace = plan_workspace_for(
        &*aidp_core::host_runner::current(),
        vault,
        project_path,
        pr.number,
        branch,
    );
    prepare_workspace(
        &*aidp_core::host_runner::current(),
        &workspace,
        vault,
        project_path,
        pr.number,
        branch,
    )
    .map_err(ensure_failure)?;
    serde_json::to_value(WorktreeCreateResponse {
        path: workspace.path.to_string_lossy().to_string(),
        branch: branch.to_string(),
    })
    .map_err(PrRouteError::from)
}

fn event_for(tracking: &FixTracking, phase: PrFixPhase) -> PrFixSessionEvent {
    PrFixSessionEvent {
        repo: tracking.repo.clone(),
        number: tracking.number,
        session_id: tracking.session_id.clone(),
        phase,
        threads: tracking.threads.clone(),
        fixed: None,
        needs_reviewer: None,
        not_relevant: None,
        unreported: None,
        assumptions: None,
        pushed_sha: None,
        worktree_kept: None,
        error: None,
        summary_missing: false,
        unanswered: None,
        reply_check: PrFixReplyCheck::NotChecked,
    }
}

fn publish(bus: &Bus, event: &PrFixSessionEvent) {
    match serde_json::to_value(event) {
        Ok(payload) => {
            bus.emit(PR_FIX_EVENT, payload);
        }
        Err(error) => warn!("pr fix event not published: {error}"),
    }
}

fn parsed_summary(transcript_tail: &str) -> Option<PrFixSummary> {
    let value = parse_summary(transcript_tail)?;
    serde_json::from_value(value).ok()
}

/// Publishes the `ended` event and removes the PR worktree once the work is pushed.
fn finish_fix(
    runner: &Arc<dyn ProcessRunner>,
    sleeper: &Sleeper,
    bus: &Bus,
    github: &Arc<dyn PrFixGithub>,
    tracking: &FixTracking,
    provider_dirs: &[String],
    outcome: SessionOutcome,
) {
    let mut event = event_for(tracking, PrFixPhase::Ended);
    let summary = parsed_summary(&outcome.transcript_tail);
    let pushed = outcome.succeeded
        && summary
            .as_ref()
            .is_some_and(|summary| summary.pushed_sha.is_some());
    match summary {
        Some(summary) => {
            event.unreported = Some(summary.unreported(&tracking.threads));
            event.fixed = Some(summary.fixed);
            event.needs_reviewer = Some(summary.needs_reviewer);
            event.not_relevant = Some(summary.not_relevant);
            event.assumptions = Some(summary.assumptions);
            event.pushed_sha = summary.pushed_sha;
        }
        None => event.summary_missing = true,
    }
    event.error = outcome.error;
    (event.reply_check, event.unanswered) = check_replies(github, tracking);
    if tracking.owned_worktree {
        let removed = pushed
            && worktrees::remove_pr_worktree(
                runner.as_ref(),
                sleeper.as_ref(),
                &tracking.project_path,
                &tracking.worktree,
                &tracking.head_branch,
                provider_dirs,
            )
            .map_err(|error| warn!("pr worktree kept: {error}"))
            .is_ok();
        if !removed {
            event.worktree_kept = Some(tracking.worktree.display().to_string());
        }
    }
    publish(bus, &event);
}

/// Tool rules the fix session may use; the provider adds the pushes to the head branch.
pub fn allowed_tools() -> Vec<String> {
    PR_FIX_BASE_ALLOWED_TOOLS
        .iter()
        .map(|rule| rule.to_string())
        .collect()
}

fn point_inputs(points: &[String]) -> Vec<SelectionPoint> {
    points
        .iter()
        .map(|point| SelectionPoint {
            id: point.clone(),
            body: point.clone(),
        })
        .collect()
}

/// Whether what the recorded holder names still exists: its session, else its native run.
fn holder_is_live(ports: &PrFixPorts<'_>, holder: &PrWorkspaceHolder, workspace_key: &str) -> bool {
    match (&holder.session_id, &holder.run_id) {
        (Some(_), _) => ports.host.busy_holder(workspace_key).is_some(),
        (None, Some(run_id)) => (ports.run_is_live)(run_id),
        (None, None) => false,
    }
}

/// Who holds the PR branch: a live stage recorded in the vault first, else the session host's answer.
fn busy_holder_of(ports: &PrFixPorts<'_>, number: u64, workspace_key: &str) -> Option<String> {
    let segment = aidp_core::vault::repo_segment(Path::new(&ports.project.path));
    if let Some(holder) = pr_workspace_holder::read(ports.vault_root, &segment, number) {
        if holder_is_live(ports, &holder, workspace_key) {
            return Some(holder.describe());
        }
        pr_workspace_holder::remove(ports.vault_root, &segment, number);
    }
    ports.host.busy_holder(workspace_key)
}

/// Handles the end of the fix session of `tracking`, then forgets it.
fn watch_fix(
    host: &dyn PrFixHost,
    runner: Arc<dyn ProcessRunner>,
    sleeper: Sleeper,
    bus: Arc<Bus>,
    github: Arc<dyn PrFixGithub>,
    tracked: Arc<PrFixTrackings>,
    tracking: FixTracking,
) {
    let provider_dirs = host.workspace_dirs();
    let session_id = tracking.session_id.clone();
    host.on_end(
        &session_id,
        Box::new(move |outcome| {
            finish_fix(
                &runner,
                &sleeper,
                &bus,
                &github,
                &tracking,
                &provider_dirs,
                outcome,
            );
            tracked.remove(&tracking.session_id);
        }),
    );
}

/// Watches again every fix session stored before the daemon stopped.
pub fn resume_fixes(
    host: &dyn PrFixHost,
    runner: Arc<dyn ProcessRunner>,
    sleeper: Sleeper,
    bus: Arc<Bus>,
    github: Arc<dyn PrFixGithub>,
    tracked: Arc<PrFixTrackings>,
) {
    for tracking in tracked.all() {
        watch_fix(
            host,
            runner.clone(),
            sleeper.clone(),
            bus.clone(),
            github.clone(),
            tracked.clone(),
            tracking,
        );
    }
}

/// [`resume_fixes`] on the real GitHub and session manager; a deleted session is forgotten.
pub(crate) fn resume_stored_fixes(app: &App) {
    for tracking in app.pr_fix_trackings.all() {
        if app.sessions.get(&tracking.session_id).is_none() {
            warn!(session = %tracking.session_id, "pr fix session is gone, its worktree is kept");
            app.pr_fix_trackings.remove(&tracking.session_id);
        }
    }
    let host = SessionsHost {
        sessions: app.sessions.clone(),
    };
    resume_fixes(
        &host,
        aidp_core::host_runner::current(),
        Arc::new(std::thread::sleep),
        app.bus.clone(),
        Arc::new(GhFixGithub),
        app.pr_fix_trackings.clone(),
    );
}

/// Refuses a selection that cannot be fixed, else reads the PR and its selected threads.
fn admit_fix(ports: &PrFixPorts<'_>, request: &PrFixRequest) -> Result<AdmittedFix, PrRouteError> {
    let (repo, number) = (request.repo.as_str(), request.number);
    if !repo.contains(REPO_SEPARATOR) {
        return Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            BAD_REPO_MESSAGE,
        ));
    }
    if request.threads.is_empty() && request.points.is_empty() {
        return Err(PrRouteError::refused(
            ApiStatus::BadRequest,
            "selection holds no thread and no point",
        ));
    }
    let pull = ports.github.pull(repo, number)?;
    if !is_authored_by_viewer(&pull) {
        return Err(not_mine());
    }
    check_open(&pull)?;
    ports
        .host
        .validate_push_branch(&pull.head_branch)
        .map_err(|error| PrRouteError::refused(ApiStatus::BadRequest, error))?;
    let document = ports.github.threads(repo, number)?;
    let (open_threads, dropped_threads) = split_selection(&document, &request.threads);
    if open_threads.is_empty() && request.points.is_empty() {
        return Err(PrRouteError::refused(
            ApiStatus::Conflict,
            "every selected thread is already resolved",
        ));
    }
    Ok(AdmittedFix {
        pull,
        document,
        open_threads,
        dropped_threads,
    })
}

/// The workspace of the fix, prepared, unless someone already holds it.
fn claim_workspace(
    ports: &PrFixPorts<'_>,
    number: u64,
    head_branch: &str,
) -> Result<FixWorkspace, PrRouteError> {
    let workspace = plan_workspace(ports, number, head_branch);
    let workspace_key = aidp_gateway_base::paths::normalize_path(&workspace.path);
    if let Some(holder) = busy_holder_of(ports, number, &workspace_key) {
        return Err(PrRouteError::refused(
            ApiStatus::Conflict,
            format!("{BUSY_MESSAGE_PREFIX}{holder}"),
        ));
    }
    prepare_workspace(
        ports.runner.as_ref(),
        &workspace,
        ports.vault_root,
        Path::new(&ports.project.path),
        number,
        head_branch,
    )
    .map_err(ensure_failure)?;
    Ok(workspace)
}

/// The autonomous session of one fix, limited to pushing `head_branch`; no prompt, model or effort.
fn fix_start_request(
    ports: &PrFixPorts<'_>,
    repo: &str,
    number: u64,
    head_branch: &str,
    workspace: &FixWorkspace,
) -> StartRequest {
    StartRequest {
        project_id: ports.project.id.clone(),
        engine: Some(Engine::Prompt.as_str().to_string()),
        workspace: Some(workspace.request.clone()),
        auto_close: Some(true),
        origin: Some(Origin {
            kind: OriginKind::PrFix.as_str().to_string(),
            r#ref: Some(format!("{repo}#{number}")),
            label: Some(format!("{repo}#{number}")),
        }),
        title: Some(format!("Fix PR {repo}#{number}")),
        env: BTreeMap::from([
            (AUTONOMOUS_ENV.to_string(), AUTONOMOUS_ENABLED.to_string()),
            (ALLOWED_PUSH_BRANCH_ENV.to_string(), head_branch.to_string()),
        ]),
        permission_mode: Some(PermissionMode::DontAsk.as_wire_str().to_string()),
        allowed_tools: allowed_tools(),
        ..Default::default()
    }
}

/// Starts the session; a launch that was only queued is withdrawn and refused.
fn start_now(ports: &PrFixPorts<'_>, start: StartRequest) -> Result<StartedSession, PrRouteError> {
    let started = ports.host.start(start).map_err(start_failure)?;
    let withdrawn = started
        .queued
        .filter(|_| ports.host.cancel_queued(&started.id));
    if let Some(reason) = withdrawn {
        let message = match reason {
            QueueReason::GlobalCeiling => SESSION_LIMIT_MESSAGE,
            QueueReason::WorkspaceBusy | QueueReason::ReadOnlyCeiling => {
                "workspace became busy before the session could start"
            }
        };
        return Err(PrRouteError::refused(ApiStatus::Conflict, message));
    }
    Ok(started)
}

/// Admits the request, prepares the workspace, starts the session and registers its end handler.
pub fn fix_pull_request(
    ports: &PrFixPorts<'_>,
    request: PrFixRequest,
) -> Result<Value, PrRouteError> {
    let AdmittedFix {
        pull,
        document,
        open_threads,
        dropped_threads,
    } = admit_fix(ports, &request)?;
    let PrFixRequest {
        repo,
        number,
        points,
        note,
        model,
        effort,
        ..
    } = request;
    let workspace = claim_workspace(ports, number, &pull.head_branch)?;

    let recipe = load_recipe(ports.skill_root)
        .map_err(|error| PrRouteError::refused(ApiStatus::Config, error.to_string()))?;
    let thread_ids: Vec<String> = open_threads
        .iter()
        .map(|thread| thread.id.clone())
        .collect();
    let prompt = render(
        &recipe,
        &PrFixRecipeInput {
            repo: repo.clone(),
            pr_number: number,
            head_branch: pull.head_branch.clone(),
            threads: open_threads,
            points: point_inputs(&points),
            note,
        },
    );
    let start = StartRequest {
        prompt: Some(prompt),
        model: Some(model.unwrap_or_else(|| {
            aidp_core::settings::current()
                .agents
                .pr_fix_model()
                .to_string()
        })),
        effort,
        ..fix_start_request(ports, &repo, number, &pull.head_branch, &workspace)
    };
    let started = start_now(ports, start)?;

    record_fix(ports, &repo, number, &started.id, &thread_ids, &points);
    let tracking = FixTracking {
        repo,
        number,
        head_branch: pull.head_branch.clone(),
        session_id: started.id.clone(),
        threads: thread_ids.clone(),
        worktree: workspace.path.clone(),
        owned_worktree: workspace.owned,
        project_path: PathBuf::from(&ports.project.path),
        viewer: pull.viewer.unwrap_or_default(),
        comment_counts: comment_counts(&document, &thread_ids),
    };
    publish(&ports.bus, &event_for(&tracking, PrFixPhase::Started));
    ports.tracked.add(&tracking);
    watch_fix(
        ports.host,
        ports.runner.clone(),
        ports.sleeper.clone(),
        ports.bus.clone(),
        ports.github.clone(),
        ports.tracked.clone(),
        tracking,
    );
    serde_json::to_value(PrFixResponse {
        session_id: started.id,
        workspace: workspace.path.display().to_string(),
        workspace_kind: workspace.kind,
        threads: thread_ids,
        dropped_threads,
    })
    .map_err(PrRouteError::from)
}

/// Marks the PR and each selected thread as handed to a fix session; failures are logged only.
fn record_fix(
    ports: &PrFixPorts<'_>,
    repo: &str,
    number: u64,
    session_id: &str,
    thread_ids: &[String],
    points: &[String],
) {
    let at = ports.clock.now_rfc3339();
    let marked = ports.marks.update(&pr_key(repo, number), |mark| {
        mark.fix_session = Some(session_id.to_string());
        for thread_id in thread_ids {
            mark.threads.insert(
                thread_id.clone(),
                PrThreadMark {
                    fix_session: session_id.to_string(),
                    at: at.clone(),
                },
            );
        }
        mark.fix_at = Some(at);
    });
    if let Err(error) = marked {
        warn!("pr fix mark not written: {error}");
    }
    let handed: Vec<String> = thread_ids.iter().chain(points).cloned().collect();
    if let Err(error) = ports.comment_state.add_handed(repo, number, &handed) {
        warn!("pr fix handed ids not written: {error}");
    }
}

/// Starts the fix session of `request` on the real GitHub, session manager and vault.
pub fn handle_fix(app: &App, request: PrFixRequest) -> Result<Value, PrRouteError> {
    let (project, vault) = project_for_repo(app, &request.repo)?;
    let skill_root = app.skill_root.clone().ok_or_else(|| {
        PrRouteError::refused(ApiStatus::Config, "the skill root cannot be resolved")
    })?;
    let host = SessionsHost {
        sessions: app.sessions.clone(),
    };
    let native_runs = app.native_runs.clone();
    let ports = PrFixPorts {
        github: Arc::new(GhFixGithub),
        run_is_live: Arc::new(move |run_id| {
            native_runs
                .get(run_id)
                .is_some_and(|view| !view.status.is_terminal())
        }),
        host: &host,
        runner: aidp_core::host_runner::current(),
        sleeper: Arc::new(std::thread::sleep),
        bus: app.bus.clone(),
        clock: &SystemClock,
        marks: &app.pr_marks,
        comment_state: &app.pr_comment_state,
        tracked: app.pr_fix_trackings.clone(),
        vault_root: vault,
        skill_root: &skill_root,
        project: &project,
    };
    fix_pull_request(&ports, request)
}

#[cfg(test)]
#[path = "../tests/unit/pr_fix_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../aidp-gateway-sessions/tests/unit/claude_argv_recorder.rs"]
mod claude_argv_recorder;

#[cfg(test)]
#[path = "../tests/unit/claude_argv_pr_fix_tests.rs"]
mod claude_argv_pr_fix_tests;

//! GitHub via the `gh` CLI.
//!
//! Two layers:
//!   * typed entry points used directly by skills (`aidp gh ...`);
//!   * `pub fn` helpers that `ci.rs` composes into CI signals, so the watcher
//!     never shells out to `gh` with ad-hoc argument strings.
//!
//! Everything is a lean projection: the `gha-fix` pipeline reads *why* a job
//! failed, not the 40 000-line raw log.

use crate::graphql_args::GraphqlArgs;
use crate::graphql_reply::graphql_reply;
use crate::models::checks_summary::ChecksSummary;
use crate::models::constants::gh_flow as flow;
use crate::models::constants::pr_checks::{NO_CHECKS_GRACE, NO_CHECKS_REPORTED, WATCH_TIMEOUT};
use crate::models::constants::process::{GH_NOT_FOUND, GH_PROGRAM};
use crate::models::enums::addressed::Addressed;
use crate::models::enums::last_by::LastBy;
use crate::models::raw_thread_comment::RawThreadComment;
use crate::models::raw_thread_node::RawThreadNode;
use crate::models::resolved_pr::ResolvedPr;
use crate::models::review_thread::ReviewThread;
use crate::models::review_threads::ReviewThreads;
use crate::models::thread_comment::ThreadComment;
use crate::pr::ChecksVerdict;
use crate::IntegrationError;
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner};
use aidp_core::tool_client::ToolClient;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tempfile::NamedTempFile;

const VIEWER_LOGIN_POINTER: &str = "/viewer/login";
const REVIEW_THREAD_NODES_POINTER: &str = "/repository/pullRequest/reviewThreads/nodes";
const NO_THREADS_REPLY: &str = "gh api graphql returned no review threads";
/// `gh pr view` of a number no pull request has.
const UNKNOWN_PR_NUMBER: &str = "Could not resolve to a PullRequest";

thread_local! {
    /// Directory every `git`/`gh` command built in this module runs in, while
    /// an `in_dir` call is active on this thread. `None` means the process cwd.
    static WORKING_DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    /// Optional process runner override scoped to the calling thread.
    static TEST_RUNNER: RefCell<Option<Arc<dyn ProcessRunner>>> = const { RefCell::new(None) };
}

struct RunnerRestore {
    previous: Option<Arc<dyn ProcessRunner>>,
}

impl Drop for RunnerRestore {
    fn drop(&mut self) {
        let previous = self.previous.take();
        TEST_RUNNER.with(|cell| *cell.borrow_mut() = previous);
    }
}

/// Runs `work` with every `git`/`gh` invocation in this module routed through `runner`.
/// Scoped to the calling thread; the previous runner is restored afterwards, even on panic.
pub fn with_runner<R>(runner: Arc<dyn ProcessRunner>, work: impl FnOnce() -> R) -> R {
    let previous = TEST_RUNNER.with(|cell| cell.replace(Some(runner)));
    let _restore = RunnerRestore { previous };
    work()
}

pub use aidp_core::host_runner::{install as install_runner, RunnerGuard as GhRunnerGuard};

/// The runner of the active [`with_runner`] on this thread, else the installed one.
pub fn injected_runner() -> Option<Arc<dyn ProcessRunner>> {
    TEST_RUNNER
        .with(|cell| cell.borrow().clone())
        .or_else(aidp_core::host_runner::installed)
}

/// Refuses GitHub when offline; an installed runner never reaches it.
fn ensure_reachable() -> anyhow::Result<()> {
    if aidp_core::host_runner::installed().is_none() {
        aidp_core::offline::ensure_online()?;
    }
    Ok(())
}

/// Puts the previous working-directory override back when dropped, so
/// `in_dir` restores it on a normal return and on a panic alike.
struct WorkingDirRestore {
    previous: Option<PathBuf>,
}

impl Drop for WorkingDirRestore {
    fn drop(&mut self) {
        let previous = self.previous.take();
        WORKING_DIR.with(|cell| *cell.borrow_mut() = previous);
    }
}

/// Runs `work` with every `git`/`gh` command of this module executing in
/// `dir`, without touching the process-wide cwd. Scoped to the calling thread;
/// the previous override comes back afterwards, even if `work` panics.
pub fn in_dir<R>(dir: &Path, work: impl FnOnce() -> R) -> R {
    let previous = WORKING_DIR.with(|cell| cell.replace(Some(dir.to_path_buf())));
    let _restore = WorkingDirRestore { previous };
    work()
}

/// The `programs.*` setting for `logical`, used as is when absolute, else resolved on `PATH`.
fn resolve_configured(logical: &str) -> Option<PathBuf> {
    let configured = aidp_core::program::configured_now(logical);
    if Path::new(&configured).is_absolute() {
        return Some(PathBuf::from(configured));
    }
    crate::resolve_program(&configured)
}

fn resolve_program_for_run(logical: &str, not_found: &str) -> anyhow::Result<String> {
    if injected_runner().is_some() {
        return Ok(aidp_core::program::configured_now(logical));
    }
    resolve_configured(logical)
        .map(|path| path.to_string_lossy().into_owned())
        .ok_or_else(|| anyhow::anyhow!("{not_found}"))
}

fn working_dir() -> Option<PathBuf> {
    WORKING_DIR.with(|cell| cell.borrow().clone())
}

/// The one way this module starts `gh`: offline refusal, configured program, the runner of
/// [`with_runner`] and the directory of [`in_dir`]. The inner result is the launch itself.
fn launch(args: &[String]) -> anyhow::Result<std::io::Result<std::process::Output>> {
    ensure_reachable()?;
    let program = resolve_program_for_run(GH_PROGRAM, GH_NOT_FOUND)?;
    let injected = injected_runner();
    let is_injected = injected.is_some();
    let runner = injected.unwrap_or_else(|| Arc::new(OsProcessRunner));
    let mut client = ToolClient::gh(runner.as_ref()).at(&program);
    if let Some(dir) = working_dir() {
        client = client.within(&dir);
    }
    Ok(client.launch(args).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound if is_injected => {
            std::io::Error::new(error.kind(), GH_NOT_FOUND)
        }
        _ => error,
    }))
}

// ----------------------------------------------------------------- shell ----

fn gh_output(args: &[&str], repo: Option<&str>) -> anyhow::Result<std::process::Output> {
    let mut full_args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    if let Some(r) = repo {
        full_args.push("--repo".to_string());
        full_args.push(r.to_string());
    }
    launch(&full_args)?.map_err(|e| anyhow::anyhow!("spawn gh: {e}"))
}

fn gh_failure(args: &[&str], out: &std::process::Output) -> anyhow::Error {
    anyhow::anyhow!(
        "gh {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr).trim()
    )
}

pub(crate) fn gh(args: &[&str], repo: Option<&str>) -> anyhow::Result<String> {
    let out = gh_output(args, repo)?;
    if !out.status.success() {
        return Err(gh_failure(args, &out));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

const MAX_PR_BODY_BYTES: usize = 256 * 1024;

/// `gh pr create`, always via `--body-file` - never `--body` on argv. Writes
/// the body to a private temp file, invokes `gh` directly (this path never
/// goes through the `gh()` helper's repo-flag plumbing, and applies no shell,
/// so no `cmd /C` fallback ever touches this argv), removes the temp file on
/// every exit path, and checks the exit code so a `gh` too old to know
/// `--body-file` fails loudly instead of silently creating a bodyless PR.
pub fn pr_create(title: &str, body: &str, base: Option<&str>) -> anyhow::Result<String> {
    pr_create_draft(title, body, base, false)
}

/// Same as [`pr_create`], adding `--draft` when `draft` is true.
pub fn pr_create_draft(
    title: &str,
    body: &str,
    base: Option<&str>,
    draft: bool,
) -> anyhow::Result<String> {
    pr_create_on(title, body, base, None, draft)
}

/// Same as [`pr_create_draft`] for the pushed branch `head`, which need not be checked out or tracked.
pub fn pr_create_for_head(
    title: &str,
    body: &str,
    head: &str,
    base: Option<&str>,
    draft: bool,
) -> anyhow::Result<String> {
    pr_create_on(title, body, base, Some(head), draft)
}

fn pr_create_on(
    title: &str,
    body: &str,
    base: Option<&str>,
    head: Option<&str>,
    draft: bool,
) -> anyhow::Result<String> {
    if body.len() > MAX_PR_BODY_BYTES {
        anyhow::bail!(
            "PR body is {} bytes, over the {MAX_PR_BODY_BYTES}-byte limit",
            body.len()
        );
    }
    let tmp_path = if body.is_empty() {
        None
    } else {
        let mut f =
            NamedTempFile::new().map_err(|e| anyhow::anyhow!("create PR body temp file: {e}"))?;
        f.write_all(body.as_bytes())
            .map_err(|e| anyhow::anyhow!("write PR body temp file: {e}"))?;
        f.flush()
            .map_err(|e| anyhow::anyhow!("flush PR body temp file: {e}"))?;
        Some(f.into_temp_path())
    };

    let result = (|| -> anyhow::Result<String> {
        let mut args = vec![
            "pr".to_string(),
            "create".to_string(),
            "--title".to_string(),
            title.to_string(),
        ];
        if let Some(p) = &tmp_path {
            args.push("--body-file".to_string());
            args.push(p.to_string_lossy().into_owned());
        }
        if let Some(b) = base {
            args.push("--base".to_string());
            args.push(b.to_string());
        }
        if let Some(branch) = head {
            args.push(flow::HEAD_FLAG.to_string());
            args.push(branch.to_string());
        }
        if draft {
            args.push("--draft".to_string());
        }
        let out = launch(&args)?.map_err(|e| anyhow::anyhow!("spawn gh: {e}"))?;
        if !out.status.success() {
            anyhow::bail!("gh pr create: {}", String::from_utf8_lossy(&out.stderr));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    })();

    // tmp_path is automatically deleted when dropped
    result
}

fn json_of(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

// -------------------------------------------------------------- pr / repo ----

pub fn repo_slug(repo: Option<&str>) -> Result<Option<String>, IntegrationError> {
    if let Some(r) = repo {
        return Ok(Some(r.to_string()));
    }
    let out = gh(&["repo", "view", "--json", "nameWithOwner"], None)
        .map_err(|e| IntegrationError::upstream(e.to_string()))?;
    Ok(json_of(&out)
        .get("nameWithOwner")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string()))
}

pub fn current_branch() -> Option<String> {
    let runner = injected_runner().unwrap_or_else(|| Arc::new(OsProcessRunner));
    let cwd = working_dir();
    let git = ToolClient::git(runner.as_ref(), cwd.as_deref().unwrap_or(Path::new(".")));
    aidp_core::git::current_branch(&git).ok().flatten()
}

const PR_FIELDS: &str =
    "number,url,title,state,headRefName,baseRefName,headRefOid,isDraft,mergeable";

/// True when a `gh pr view` failure is the everyday "this branch has no pull
/// request" case, not an actual `gh` malfunction.
pub fn is_no_pr_found(message: &str) -> bool {
    message.to_lowercase().contains("no pull requests found")
}

/// Resolve the PR in play. `pr` may be a number, a URL, or `None` (current branch).
/// Collapses every `gh` failure into `None` alongside the ordinary "no PR for
/// this branch" case - use [`pr_resolve_checked`] where the two must be told
/// apart.
pub fn pr_resolve(pr: Option<&str>, repo: Option<&str>) -> Option<ResolvedPr> {
    pr_resolve_checked(pr, repo).ok().flatten()
}

/// Resolve the PR in play, distinguishing "gh ran fine and found nothing" from
/// "gh itself failed" (missing, unauthenticated, rate-limited, non-zero exit).
/// `Ok(None)` is the former; `Err` is the latter, carrying `gh`'s own message.
pub fn pr_resolve_checked(
    pr: Option<&str>,
    repo: Option<&str>,
) -> Result<Option<ResolvedPr>, IntegrationError> {
    let mut args: Vec<String> = vec!["pr".into(), "view".into()];
    if let Some(p) = pr.filter(|s| !s.is_empty() && !s.contains("{{")) {
        args.push(p.to_string());
    }
    args.push("--json".into());
    args.push(PR_FIELDS.into());
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let out = match gh(&refs, repo) {
        Ok(out) => out,
        Err(e) if is_no_pr_found(&e.to_string()) => return Ok(None),
        Err(e) => return Err(IntegrationError::upstream(e.to_string())),
    };
    let v = json_of(&out);
    let Some(number) = v.get("number").and_then(Value::as_u64) else {
        return Ok(None);
    };
    let text = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
    Ok(Some(ResolvedPr {
        base_ref: text("baseRefName"),
        head_ref: text("headRefName"),
        head_sha: text("headRefOid"),
        is_draft: v.get("isDraft").and_then(Value::as_bool),
        mergeable: text("mergeable"),
        number,
        repo: repo_slug(repo).ok().flatten(),
        state: text("state"),
        title: text("title"),
        url: text("url"),
    }))
}

// ---------------------------------------------------------------- checks ----

/// Every check run on the PR, bucketed by `gh pr checks` (pass | fail | pending | skipping | cancel).
/// A non-zero exit with a JSON array on stdout is data.
pub fn pr_checks(pr: Option<&str>, repo: Option<&str>) -> anyhow::Result<ChecksSummary> {
    let mut args: Vec<String> = vec!["pr".into(), "checks".into()];
    if let Some(p) = pr.filter(|s| !s.is_empty()) {
        args.push(p.to_string());
    }
    args.push("--json".into());
    args.push("name,state,bucket,link,workflow,event,description,completedAt".into());
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let out = gh_output(&refs, repo)?;
    let all: Vec<Value> = match serde_json::from_slice(&out.stdout) {
        Ok(all) => all,
        Err(_) if String::from_utf8_lossy(&out.stderr).contains(NO_CHECKS_REPORTED) => Vec::new(),
        Err(error) if out.status.success() => anyhow::bail!("gh pr checks: {error}"),
        Err(_) => return Err(gh_failure(&refs, &out)),
    };
    let pick = |bucket: &str| -> Vec<Value> {
        all.iter()
            .filter(|c| c.get("bucket").and_then(|b| b.as_str()) == Some(bucket))
            .cloned()
            .collect()
    };
    let failing = {
        let mut v = pick("fail");
        v.extend(pick("cancel"));
        v
    };
    let pending = pick("pending");
    let conclusion = if !failing.is_empty() {
        ChecksVerdict::Failed
    } else if !pending.is_empty() {
        ChecksVerdict::Pending
    } else if all.is_empty() {
        ChecksVerdict::None
    } else {
        ChecksVerdict::Passed
    };
    Ok(ChecksSummary {
        conclusion,
        total: all.len(),
        failing,
        pending,
        all,
    })
}

/// [`pr_checks`] polled until no check is pending or one has failed; an error past `timeout`.
pub fn pr_checks_watch(
    pr: Option<&str>,
    repo: Option<&str>,
    timeout: Duration,
    poll_interval: Duration,
) -> anyhow::Result<ChecksSummary> {
    let started = Instant::now();
    loop {
        let checks = pr_checks(pr, repo)?;
        let unregistered =
            checks.conclusion == ChecksVerdict::None && started.elapsed() < NO_CHECKS_GRACE;
        if checks.conclusion != ChecksVerdict::Pending && !unregistered {
            return Ok(checks);
        }
        let remaining = timeout.saturating_sub(started.elapsed());
        if remaining.is_zero() {
            return Err(IntegrationError::upstream(WATCH_TIMEOUT).into());
        }
        std::thread::sleep(poll_interval.min(remaining));
    }
}

// ----------------------------------------------------------- review threads ----

pub(crate) const THREADS_QUERY: &str = r#"
query($owner:String!,$name:String!,$number:Int!,$endCursor:String){
  viewer{ login }
  repository(owner:$owner,name:$name){
    pullRequest(number:$number){
      reviewThreads(first:100,after:$endCursor){
        pageInfo{ hasNextPage endCursor }
        nodes{
          id isResolved isOutdated path line startLine
          comments(first:50){ totalCount nodes{ id databaseId author{login} body createdAt url diffHunk } }
        }
      }
    }
  }
}"#;

const MAX_THREAD_COMMENTS: i64 = 50;

/// Lists review threads with no thread reported as indirectly addressed.
pub fn pr_review_threads(
    pr: Option<&str>,
    repo: Option<&str>,
    include_resolved: bool,
) -> anyhow::Result<ReviewThreads> {
    let resolved = pr_resolve_required(pr, repo)?;
    pr_review_threads_of(resolved, repo, include_resolved, &HashSet::new())
}

/// Like [`pr_resolve_checked`], where finding no pull request is an error too.
pub fn pr_resolve_required(pr: Option<&str>, repo: Option<&str>) -> anyhow::Result<ResolvedPr> {
    pr_resolve_checked(pr, repo)?
        .ok_or_else(|| anyhow::anyhow!("no pull request for this branch (and none given)"))
}

/// Lists the review threads of `resolved`; thread ids in `handed` are reported as indirectly addressed.
pub fn pr_review_threads_of(
    resolved: ResolvedPr,
    repo: Option<&str>,
    include_resolved: bool,
    handed: &HashSet<String>,
) -> anyhow::Result<ReviewThreads> {
    let number = resolved.number;
    let slug = match resolved.repo {
        Some(slug) => slug,
        None => repo_slug(repo)?.ok_or_else(|| anyhow::anyhow!("cannot resolve owner/repo"))?,
    };
    let (owner, name) = slug
        .split_once('/')
        .ok_or_else(|| anyhow::anyhow!("bad repo slug {slug}"))?;

    let args = GraphqlArgs::new(THREADS_QUERY)
        .paginated()
        .string("owner", owner)
        .string("name", name)
        .typed("number", number)
        .into_vec();
    let text = gh(&args.iter().map(String::as_str).collect::<Vec<_>>(), None)?;
    let v = crate::pr::merge_graphql_pages(graphql_reply(&text)?)
        .ok_or_else(|| IntegrationError::upstream(NO_THREADS_REPLY))?;
    let viewer = v
        .pointer(VIEWER_LOGIN_POINTER)
        .and_then(|login| login.as_str())
        .unwrap_or_default();
    let nodes = v
        .pointer(REVIEW_THREAD_NODES_POINTER)
        .and_then(|n| n.as_array())
        .cloned()
        .unwrap_or_default();

    let all_threads: Vec<ReviewThread> = nodes
        .iter()
        .map(|node| derive_review_thread(node, viewer, handed))
        .collect::<Result<_, _>>()?;
    let unresolved = all_threads.iter().filter(|t| !t.is_resolved).count();
    let threads: Vec<ReviewThread> = all_threads
        .into_iter()
        .filter(|thread| include_resolved || !thread.is_resolved)
        .collect();
    Ok(ReviewThreads {
        pr: number,
        repo: slug,
        total: nodes.len(),
        unresolved,
        threads,
    })
}

/// Builds a thread from a raw GraphQL node, deriving `lastBy`, `addressed` and
/// `waitingOnReviewer` without any gh call.
pub fn derive_review_thread(
    node: &Value,
    viewer: &str,
    handed: &HashSet<String>,
) -> Result<ReviewThread, serde_json::Error> {
    let raw: RawThreadNode = serde_json::from_value(node.clone())?;
    let total = raw.comments.total_count;
    let comments: Vec<ThreadComment> = raw
        .comments
        .nodes
        .into_iter()
        .map(|comment| thread_comment(comment, viewer))
        .collect();
    let is_resolved = raw.is_resolved;
    let is_outdated = raw.is_outdated;
    let thread_id = raw.id;

    let last_by = match comments.last() {
        Some(last) if last.is_mine => LastBy::Me,
        _ => LastBy::Other,
    };
    let addressed = if is_outdated == Some(true) {
        Addressed::Direct
    } else if thread_id.as_ref().is_some_and(|id| handed.contains(id)) {
        Addressed::Indirect
    } else {
        Addressed::No
    };
    let first = comments.first();
    Ok(ReviewThread {
        thread_id,
        reply_to_id: first.and_then(|c| c.id.clone()),
        is_resolved,
        is_outdated,
        path: raw.path,
        line: raw.line,
        author: first.and_then(|c| c.author.clone()),
        created_at: first.and_then(|c| c.created_at.clone()),
        body: first.and_then(|c| c.body.clone()),
        start_line: raw.start_line,
        comments_truncated: total > MAX_THREAD_COMMENTS,
        waiting_on_reviewer: !is_resolved && last_by == LastBy::Me,
        last_by,
        addressed,
        comments,
    })
}

fn thread_comment(raw: RawThreadComment, viewer: &str) -> ThreadComment {
    let author = raw.author.and_then(|author| author.login);
    ThreadComment {
        id: raw.id,
        database_id: raw.database_id,
        is_mine: !viewer.is_empty() && author.as_deref() == Some(viewer),
        author,
        body: raw.body,
        created_at: raw.created_at,
        url: raw.url,
        diff_hunk: raw.diff_hunk,
    }
}

// ------------------------------------------------------------------- runs ----

/// Runs `gh` with `args` and returns its stdout, failing with `label` and stderr.
pub(crate) fn gh_stdout(label: &str, args: &[&str]) -> anyhow::Result<String> {
    let args: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let out = launch(&args)??;
    if !out.status.success() {
        anyhow::bail!("{label}: {}", String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Raw `gh pr view --json` projection of a PR.
pub fn pr_view(pr: &str) -> anyhow::Result<String> {
    gh_stdout(
        "gh pr view",
        &[
            "pr",
            "view",
            pr,
            "--json",
            "number,url,title,state,mergeable",
        ],
    )
}

/// Raw `gh pr diff` text of a PR.
pub fn pr_diff(pr: &str) -> anyhow::Result<String> {
    gh_stdout("gh pr diff", &["pr", "diff", pr])
}

/// The PR in play, or `{found:false}` when none resolves; any other `gh` failure is an error.
pub fn pr_resolve_or_missing(
    pr: Option<&str>,
    repo: Option<&str>,
) -> Result<Value, IntegrationError> {
    let found = match pr_resolve_checked(pr, repo) {
        Err(error) if error.to_string().contains(UNKNOWN_PR_NUMBER) => None,
        other => other?,
    };
    Ok(match found {
        Some(resolved) => serde_json::to_value(resolved)
            .map_err(|error| IntegrationError::upstream(error.to_string()))?,
        None => json!({"found": false}),
    })
}

#[cfg(test)]
#[path = "../tests/unit/gh_tests.rs"]
mod gh_tests;

#[cfg(test)]
#[path = "../tests/unit/review_threads_tests.rs"]
mod review_threads_tests;

const REPO_LIST_FIELDS: &str = "nameWithOwner,name,description,isPrivate,updatedAt";
const REPO_LIST_LIMIT: &str = "200";

/// `gh repo list --limit 200 --json ...` of the authenticated account: the raw JSON array.
pub fn repo_list_json() -> anyhow::Result<String> {
    gh(
        &[
            "repo",
            "list",
            "--limit",
            REPO_LIST_LIMIT,
            "--json",
            REPO_LIST_FIELDS,
        ],
        None,
    )
}

/// `gh repo clone <repo> <dest>`, synchronously.
pub fn repo_clone(repo: &str, dest: &Path) -> anyhow::Result<()> {
    gh(&["repo", "clone", repo, &dest.to_string_lossy()], None).map(|_| ())
}

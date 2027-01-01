//! One git worktree per ticket at `<root>/<repo>/<KEY>/.worktree` ([`worktrees_root`]), on `feat/<KEY>`.
//! Every git call goes through [`ProcessRunner`] so tests can script it.

use aidp_util::names::AIDP_DIR;
use aidp_util::programs::GIT_PROGRAM;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aidp_core::process_runner::{ProcessRunner, ProcessSpec};
use aidp_core::safe_name;
use aidp_core::vault::worktrees_root;

pub use crate::models::constants::git_lock::{LOCK_ATTEMPTS, LOCK_RETRY_DELAY};
use crate::models::constants::git_lock::{LOCK_FILE_MARKER, LOCK_HELD_MARKERS};
use crate::models::constants::pr_fix::{PR_WORKTREE_DIR, PR_WORKTREE_DIR_PREFIX};
pub use crate::models::enums::WorkspaceKind;
use crate::models::git_branches_response::GitBranchesResponse;
use crate::models::worktree_create_request::WorktreeCreateRequest;
use crate::models::worktree_create_response::WorktreeCreateResponse;
pub use crate::models::Workspace;
use crate::models::WorkspaceRequest;
pub use crate::paths::normalize_path;

/// Directory name of a ticket's worktree under its ticket folder.
pub const WORKTREE_DIR: &str = ".worktree";
/// Namespace of the refs that keep work saved before a worktree is deleted.
pub const WIP_REF_PREFIX: &str = "refs/aidp-wip/";
/// Prefix of the branch every ticket works on.
pub const BRANCH_PREFIX: &str = "feat/";
/// Prefix of the branch every scratch worktree works on.
pub const SCRATCH_BRANCH_PREFIX: &str = "scratch/";
/// Prefix of a scratch worktree's folder and of its WIP ref key.
pub const SCRATCH_DIR_PREFIX: &str = "scratch-";
/// Attempts made to delete a worktree before giving up.
pub const REMOVE_ATTEMPTS: u32 = 6;
/// Pause after the first failed delete attempt; the pause after attempt `n` is `n` times this.
pub const REMOVE_RETRY_DELAY: Duration = Duration::from_secs(3);

const AIDP_JSON_FILES: &str = ".aidp/*.json";
const KEY_FIELD: &str = "key";
const GIT_DIR_FLAG: &str = "-C";
const WORKTREE_LIST_FIELD: &str = "worktree ";
const HEAD_FIELD: &str = "HEAD ";
const BRANCH_FIELD: &str = "branch ";
const DETACHED_FIELD: &str = "detached";
const LOCKED_FIELD: &str = "locked";
const PRUNABLE_FIELD: &str = "prunable";
const HEADS_REF_PREFIX: &str = "refs/heads/";
const BRANCH_DIR_COLLISION: &str = "worktree directory already holds another branch";
const REMOTES_ORIGIN_PREFIX: &str = "refs/remotes/origin/";
const ORIGIN_REMOTE: &str = "origin";
const ORIGIN_HEAD_REF: &str = "refs/remotes/origin/HEAD";
const MASTER_BRANCH: &str = "master";
const MAIN_BRANCH: &str = "main";
const IGNORED_STATUS_PREFIX: &str = "!!";
const WIP_COMMIT_PREFIX: &str = "wip(";
const WIP_COMMIT_SUFFIX: &str = "): sauvegarde avant suppression";
const WIP_SHA_LEN: usize = 12;
const WILDCARD: char = '*';
const BRANCH_ELSEWHERE_SLUG: &str = "branch-checked-out-elsewhere";
const GIT_SLUG: &str = "git";
const IO_SLUG: &str = "io";
const INVALID_KEY_SLUG: &str = "invalid-key";
const NO_DEFAULT_BRANCH_MESSAGE: &str = "no default branch found on origin";
const SLASH_STR: &str = "/";
const SLASH: char = '/';
const GIT_WORKTREE: &str = "worktree";
const GIT_LIST: &str = "list";
const GIT_STATUS: &str = "status";
const GIT_FETCH: &str = "fetch";
const GIT_ADD: &str = "add";
const GIT_COMMIT: &str = "commit";
const GIT_REV_PARSE: &str = "rev-parse";
const GIT_MERGE_BASE: &str = "merge-base";
const GIT_UPDATE_REF: &str = "update-ref";
const GIT_REMOVE: &str = "remove";
const GIT_BRANCH: &str = "branch";
const GIT_PRUNE: &str = "prune";
const GIT_MERGE: &str = "merge";
const GIT_CHECKOUT: &str = "checkout";
const GIT_REV_LIST: &str = "rev-list";
const GIT_SHOW_REF: &str = "show-ref";
const GIT_SYMBOLIC_REF: &str = "symbolic-ref";
const GIT_LS_FILES: &str = "ls-files";
const FLAG_PORCELAIN: &str = "--porcelain";
const FLAG_ALL: &str = "-A";
const FLAG_NO_VERIFY: &str = "--no-verify";
const FLAG_MESSAGE: &str = "-m";
const FLAG_FORCE: &str = "--force";
const FLAG_DELETE_FORCE: &str = "-D";
const FLAG_DELETE_SAFE: &str = "-d";
const FLAG_PRUNE_REMOTE: &str = "--prune";
const FLAG_NEW_BRANCH: &str = "-b";
const FLAG_NO_TRACK: &str = "--no-track";
const FLAG_TRACK: &str = "--track";
const FLAG_FF_ONLY: &str = "--ff-only";
const FLAG_DETACH: &str = "--detach";
const FLAG_COUNT: &str = "--count";
const FLAG_IS_ANCESTOR: &str = "--is-ancestor";
const NO_COMMIT_COUNT: &str = "0";
const FLAG_VERIFY: &str = "--verify";
const FLAG_QUIET: &str = "--quiet";
const FLAG_NUL_SEPARATED: &str = "-z";
const FLAG_END_OF_OPTIONS: &str = "--";
const REV_HEAD: &str = "HEAD";
const FLAG_ABBREV_REF: &str = "--abbrev-ref";
const GIT_DIR_ENTRY: &str = ".git";
const FLAG_SHOW_TOPLEVEL: &str = "--show-toplevel";
const GIT_FOR_EACH_REF: &str = "for-each-ref";
const GIT_CHECK_REF_FORMAT: &str = "check-ref-format";
const FLAG_BRANCH: &str = "--branch";
const FLAG_IS_INSIDE_WORK_TREE: &str = "--is-inside-work-tree";
const FLAG_REFNAME_SHORT: &str = "--format=%(refname:short)";
const FLAG_REF_WITH_TRACK: &str = "--format=%(refname:short)\t%(objectname)\t%(upstream:track)";
const UPSTREAM_GONE_MARKER: &str = "[gone]";
const REASON_LOCAL_CHANGES: &str = "local changes";
const REASON_COMMITS_AHEAD: &str = "commits ahead of origin";
const REASON_UNPUSHED_COMMITS: &str = "unpushed commits";
const TAB_CHAR: char = '\t';
pub const BRANCH_WORKTREES_DIR: &str = "worktrees";

/// One entry of `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    pub path: PathBuf,
    pub head: String,
    pub branch: Option<String>,
    pub detached: bool,
    pub locked: bool,
    pub prunable: bool,
}

/// Outcome of [`ensure`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ensured {
    pub workspace: Workspace,
    pub reused: bool,
}

/// Outcome of [`remove`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    pub salvaged_ref: Option<String>,
}

/// Why a worktree could not be prepared.
#[derive(Debug, thiserror::Error)]
pub enum EnsureError {
    #[error("branch already checked out at {}", path.display())]
    BranchCheckedOutElsewhere { path: PathBuf },
    #[error("git failed: {0}")]
    Git(String),
    #[error("invalid ticket key: {0}")]
    InvalidKey(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl EnsureError {
    /// Stable machine-read value for the error.
    pub fn slug(&self) -> &'static str {
        match self {
            Self::BranchCheckedOutElsewhere { .. } => BRANCH_ELSEWHERE_SLUG,
            Self::Git(_) => GIT_SLUG,
            Self::InvalidKey(_) => INVALID_KEY_SLUG,
            Self::Io(_) => IO_SLUG,
        }
    }
}

/// Why a worktree could not be saved or deleted.
#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    #[error("git failed: {0}")]
    Git(String),
    #[error("invalid ticket key: {0}")]
    InvalidKey(String),
    #[error("{} is not a git worktree and holds other files: left in place", path.display())]
    Stale { path: PathBuf },
    #[error("worktree {} has unsaved work ({detail}): left in place", path.display())]
    Dirty { path: PathBuf, detail: String },
    #[error("worktree {} still in use after {attempts} attempts: {detail}", path.display())]
    Locked {
        path: PathBuf,
        attempts: u32,
        detail: String,
    },
}

struct GitOutput {
    success: bool,
    stdout: String,
    stderr: String,
}

/// Path of a ticket's worktree. The key must already satisfy [`safe_name::check`].
pub fn worktree_path(vault: &Path, repo: &str, key: &str) -> PathBuf {
    worktrees_root(vault)
        .join(repo)
        .join(key)
        .join(WORKTREE_DIR)
}

/// Ticket key owning a path shaped `.../<KEY>/.worktree`, `None` for any other path.
pub fn worktree_owner(path: &Path) -> Option<String> {
    if path.file_name()?.to_str()? != WORKTREE_DIR {
        return None;
    }
    Some(path.parent()?.file_name()?.to_str()?.to_string())
}

/// Path of a pull request's worktree: `<root>/<repo>/PR-<number>/.worktree`.
pub fn pr_worktree_path(vault: &Path, repo: &str, number: u64) -> PathBuf {
    worktrees_root(vault)
        .join(repo)
        .join(format!("{PR_WORKTREE_DIR_PREFIX}{number}"))
        .join(PR_WORKTREE_DIR)
}

/// A session workspace request for an existing directory.
pub fn path_workspace_request(path: &Path) -> WorkspaceRequest {
    WorkspaceRequest {
        kind: WorkspaceKind::Path,
        ticket: None,
        name: None,
        path: Some(path.display().to_string()),
    }
}

/// The ticket worktree of `key` as a path workspace request, when it exists on disk.
pub fn ticket_path_request(
    vault: &Path,
    project_path: &Path,
    key: &str,
) -> Option<WorkspaceRequest> {
    let repo = aidp_core::vault::repo_segment(project_path);
    let path = worktree_path(vault, &repo, key);
    path.is_dir().then(|| path_workspace_request(&path))
}

/// Branch a ticket works on.
pub fn branch_for(key: &str) -> String {
    format!("{BRANCH_PREFIX}{key}")
}

/// Parse `git worktree list --porcelain`.
pub fn parse_worktree_list(porcelain: &str) -> Vec<WorktreeEntry> {
    let mut entries = Vec::new();
    let mut current: Option<WorktreeEntry> = None;
    for line in porcelain.lines() {
        if let Some(path) = line.strip_prefix(WORKTREE_LIST_FIELD) {
            entries.extend(current.take());
            current = Some(WorktreeEntry {
                path: PathBuf::from(path.trim()),
                head: String::new(),
                branch: None,
                detached: false,
                locked: false,
                prunable: false,
            });
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        if let Some(head) = line.strip_prefix(HEAD_FIELD) {
            entry.head = head.trim().to_string();
        } else if let Some(branch) = line.strip_prefix(BRANCH_FIELD) {
            let branch = branch.trim();
            entry.branch = Some(
                branch
                    .strip_prefix(HEADS_REF_PREFIX)
                    .unwrap_or(branch)
                    .to_string(),
            );
        } else if line.starts_with(DETACHED_FIELD) {
            entry.detached = true;
        } else if line.starts_with(LOCKED_FIELD) {
            entry.locked = true;
        } else if line.starts_with(PRUNABLE_FIELD) {
            entry.prunable = true;
        }
    }
    entries.extend(current);
    entries
}

/// Entries whose path lies under [`worktrees_root`].
pub fn under_pipelines(entries: &[WorktreeEntry], vault: &Path) -> Vec<WorktreeEntry> {
    let root = format!("{}/", normalize_path(&worktrees_root(vault)));
    entries
        .iter()
        .filter(|entry| normalize_path(&entry.path).starts_with(&root))
        .cloned()
        .collect()
}

/// True when `git status --porcelain` shows work worth saving: tracked changes or untracked files.
pub fn needs_salvage(porcelain_status: &str) -> bool {
    porcelain_status
        .lines()
        .any(|line| !line.trim().is_empty() && !line.starts_with(IGNORED_STATUS_PREFIX))
}

/// Default branch: the `origin/HEAD` target, then `master`, then `main`.
pub fn default_branch(
    origin_head_ref: Option<&str>,
    has_master: bool,
    has_main: bool,
) -> Option<String> {
    let from_head = origin_head_ref
        .map(|reference| reference.trim())
        .and_then(|reference| reference.strip_prefix(REMOTES_ORIGIN_PREFIX))
        .filter(|name| !name.is_empty())
        .map(str::to_string);
    from_head
        .or_else(|| has_master.then(|| MASTER_BRANCH.to_string()))
        .or_else(|| has_main.then(|| MAIN_BRANCH.to_string()))
}

fn git(runner: &dyn ProcessRunner, dir: &Path, args: &[&str]) -> Result<GitOutput, String> {
    let spec = ProcessSpec::new(GIT_PROGRAM)
        .arg(GIT_DIR_FLAG)
        .arg(dir.to_string_lossy().to_string())
        .args(args.iter().copied());
    let output = runner.output(&spec).map_err(|error| error.to_string())?;
    Ok(GitOutput {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

fn git_checked(runner: &dyn ProcessRunner, dir: &Path, args: &[&str]) -> Result<GitOutput, String> {
    let output = git(runner, dir, args)?;
    if output.success {
        Ok(output)
    } else {
        Err(format!("{}: {}", args.join(" "), output.stderr.trim()))
    }
}

/// True when `path` is itself the root of a git worktree, not a folder nested in another repository.
pub fn is_worktree_root(runner: &dyn ProcessRunner, path: &Path) -> bool {
    git(runner, path, &[GIT_REV_PARSE, FLAG_SHOW_TOPLEVEL])
        .ok()
        .filter(|output| output.success)
        .is_some_and(|output| {
            normalize_path(Path::new(output.stdout.trim())) == normalize_path(path)
        })
}

/// `git_checked` run in a worktree; refuses when git would walk up to another repository.
fn git_in_worktree(
    runner: &dyn ProcessRunner,
    path: &Path,
    args: &[&str],
) -> Result<GitOutput, String> {
    if !is_worktree_root(runner, path) {
        return Err(format!("{} is not a git worktree", path.display()));
    }
    git_checked(runner, path, args)
}

const GIT_ERROR_MAX_CHARS: usize = 2000;

/// True when git's error says a `*.lock` file is held by another git process.
pub fn is_lock_contention(stderr: &str) -> bool {
    stderr.contains(LOCK_FILE_MARKER)
        && LOCK_HELD_MARKERS
            .iter()
            .any(|marker| stderr.contains(marker))
}

/// `git_checked`, retried a bounded number of times while git reports a held lock.
/// The error keeps git's own message (stderr), truncated.
fn git_checked_retrying(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    dir: &Path,
    args: &[&str],
) -> Result<GitOutput, String> {
    let mut attempt = 1;
    loop {
        let output = git(runner, dir, args)?;
        if output.success {
            return Ok(output);
        }
        if attempt < LOCK_ATTEMPTS && is_lock_contention(&output.stderr) {
            sleeper(LOCK_RETRY_DELAY * attempt);
            attempt += 1;
            continue;
        }
        let detail: String = output
            .stderr
            .trim()
            .chars()
            .take(GIT_ERROR_MAX_CHARS)
            .collect();
        return Err(format!("{}: {detail}", args.join(" ")));
    }
}

/// The lock that serializes the `git worktree add` calls of one project (concurrent adds contend
/// on the repository's index and ref locks). The `git fetch` never runs under it.
fn project_lock(project: &Path) -> std::sync::Arc<std::sync::Mutex<()>> {
    static LOCKS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<std::sync::Mutex<()>>>>,
    > = std::sync::OnceLock::new();
    let mut locks = LOCKS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    locks.entry(normalize_path(project)).or_default().clone()
}

/// The branch checked out at `dir`, or `None` when it cannot be read or HEAD is detached.
pub fn current_branch(runner: &dyn ProcessRunner, dir: &Path) -> Option<String> {
    let output = git(runner, dir, &[GIT_REV_PARSE, FLAG_ABBREV_REF, REV_HEAD]).ok()?;
    let branch = output.stdout.trim();
    (output.success && !branch.is_empty() && branch != REV_HEAD).then(|| branch.to_string())
}

fn ref_exists(runner: &dyn ProcessRunner, project: &Path, reference: &str) -> bool {
    git(
        runner,
        project,
        &[GIT_SHOW_REF, FLAG_VERIFY, FLAG_QUIET, reference],
    )
    .map(|output| output.success)
    .unwrap_or(false)
}

fn resolve_base(runner: &dyn ProcessRunner, project: &Path) -> Result<String, String> {
    let origin_head = git(
        runner,
        project,
        &[GIT_SYMBOLIC_REF, FLAG_QUIET, ORIGIN_HEAD_REF],
    )
    .ok()
    .filter(|output| output.success)
    .map(|output| output.stdout);
    default_branch(origin_head.as_deref(), false, false)
        .or_else(|| {
            let master = format!("{REMOTES_ORIGIN_PREFIX}{MASTER_BRANCH}");
            default_branch(None, ref_exists(runner, project, &master), false)
        })
        .or_else(|| {
            let main = format!("{REMOTES_ORIGIN_PREFIX}{MAIN_BRANCH}");
            default_branch(None, false, ref_exists(runner, project, &main))
        })
        .map(|name| format!("{ORIGIN_REMOTE}/{name}"))
        .ok_or_else(|| NO_DEFAULT_BRANCH_MESSAGE.to_string())
}

/// Every worktree of the project, as git reports them.
fn all_entries(runner: &dyn ProcessRunner, project: &Path) -> Vec<WorktreeEntry> {
    git(runner, project, &[GIT_WORKTREE, GIT_LIST, FLAG_PORCELAIN])
        .ok()
        .filter(|output| output.success)
        .map(|output| parse_worktree_list(&output.stdout))
        .unwrap_or_default()
}

/// Whether git still backs this registration with a directory.
fn is_live(entry: &WorktreeEntry) -> bool {
    !entry.prunable && entry.path.is_dir()
}

/// The registration of `path` when it is live. A dead one is pruned, so the path can be added again.
fn live_entry(
    runner: &dyn ProcessRunner,
    project: &Path,
    entries: &mut Vec<WorktreeEntry>,
    path: &Path,
) -> Option<WorktreeEntry> {
    let wanted = normalize_path(path);
    let entry = entries
        .iter()
        .find(|entry| normalize_path(&entry.path) == wanted)?;
    if is_live(entry) {
        return Some(entry.clone());
    }
    prune_worktrees(runner, project);
    *entries = all_entries(runner, project);
    None
}

/// Whether `branch` belongs to ticket `key`: its last `/` segment is the key.
fn is_ticket_branch(branch: &str, key: &str) -> bool {
    branch.rsplit(SLASH).next() == Some(key)
}

fn collision(path: &Path, held: &str) -> EnsureError {
    EnsureError::Git(format!(
        "{BRANCH_DIR_COLLISION}: {} ({held})",
        path.display()
    ))
}

/// The project's worktrees that live under [`worktrees_root`].
pub fn list(runner: &dyn ProcessRunner, project: &Path, vault: &Path) -> Vec<WorktreeEntry> {
    under_pipelines(&all_entries(runner, project), vault)
}

/// Number of changed or untracked, non-ignored paths in a worktree.
pub fn modified_count(runner: &dyn ProcessRunner, path: &Path) -> usize {
    git_in_worktree(runner, path, &[GIT_STATUS, FLAG_PORCELAIN])
        .ok()
        .map(|output| {
            output
                .stdout
                .lines()
                .filter(|line| !line.trim().is_empty() && !line.starts_with(IGNORED_STATUS_PREFIX))
                .count()
        })
        .unwrap_or(0)
}

fn worktree_workspace(path: PathBuf, branch: String) -> Workspace {
    Workspace {
        kind: WorkspaceKind::Ticket,
        path,
        branch: Some(branch),
        name: None,
    }
}

/// Reuse or create the worktree of `key` on `feat/<key>`.
/// Refuses, creating nothing, when the branch is checked out elsewhere.
/// Creations of one project are serialized (concurrent `git worktree add` contend on its index and
/// ref locks), but the `git fetch` runs outside the lock: a slow fetch of one ticket never makes
/// another ticket, hence another lane, wait.
pub fn ensure(
    runner: &dyn ProcessRunner,
    project: &Path,
    vault: &Path,
    repo: &str,
    key: &str,
    copy: &[String],
) -> Result<Ensured, EnsureError> {
    ensure_with_sleeper(runner, &std::thread::sleep, project, vault, repo, key, copy)
}

/// [`ensure`] for a ticket that starts from `base` (a branch of `origin`) instead of the default branch.
/// The base only matters while the ticket branch exists neither locally nor on `origin`.
pub fn ensure_based(
    runner: &dyn ProcessRunner,
    project: &Path,
    vault: &Path,
    repo: &str,
    key: &str,
    copy: &[String],
    base: Option<&str>,
) -> Result<Ensured, EnsureError> {
    ensure_with_sleeper_based(
        runner,
        &std::thread::sleep,
        project,
        vault,
        repo,
        key,
        copy,
        base,
    )
}

/// The worktree of `key` when its directory already holds the ticket branch: one git spawn, no
/// fetch, no lock. `None` means the caller must go through [`ensure_based`].
pub fn reuse_existing(
    runner: &dyn ProcessRunner,
    vault: &Path,
    repo: &str,
    key: &str,
) -> Option<Ensured> {
    safe_name::check(KEY_FIELD, key).ok()?;
    let path = worktree_path(vault, repo, key);
    let branch = branch_for(key);
    (path.join(GIT_DIR_ENTRY).exists()
        && current_branch(runner, &path).as_deref() == Some(branch.as_str()))
    .then(|| Ensured {
        workspace: worktree_workspace(path, branch),
        reused: true,
    })
}

/// Copies the missing local files and hydrates Unity: what follows `git worktree add`.
/// Safe to run again, so a reuse finishes a preparation that was interrupted.
pub fn complete_preparation(
    runner: &dyn ProcessRunner,
    project: &Path,
    worktree: &Path,
    copy: &[String],
) -> Result<(), EnsureError> {
    copy_local_files(runner, project, worktree, copy)?;
    try_hydrate_unity_worktree(runner, project, worktree);
    Ok(())
}

/// [`ensure`] with the pause between lock retries supplied by the caller.
pub fn ensure_with_sleeper(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    vault: &Path,
    repo: &str,
    key: &str,
    copy: &[String],
) -> Result<Ensured, EnsureError> {
    ensure_with_sleeper_based(runner, sleeper, project, vault, repo, key, copy, None)
}

/// [`ensure_based`] with the pause between lock retries supplied by the caller.
#[allow(clippy::too_many_arguments)]
pub fn ensure_with_sleeper_based(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    vault: &Path,
    repo: &str,
    key: &str,
    copy: &[String],
    base: Option<&str>,
) -> Result<Ensured, EnsureError> {
    safe_name::check(KEY_FIELD, key).map_err(|error| EnsureError::InvalidKey(error.to_string()))?;
    // The fetch is outside the lock: it can be slow and does not touch the worktree being added.
    let fetch_started = std::time::Instant::now();
    let _ = git(runner, project, &[GIT_FETCH, ORIGIN_REMOTE]);
    tracing::info!(
        key,
        elapsed_ms = fetch_started.elapsed().as_millis() as u64,
        "worktree: git fetch"
    );
    let lock = project_lock(project);
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    ensure_locked(runner, sleeper, project, vault, repo, key, copy, base)
}

#[allow(clippy::too_many_arguments)]
fn ensure_locked(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    vault: &Path,
    repo: &str,
    key: &str,
    copy: &[String],
    base: Option<&str>,
) -> Result<Ensured, EnsureError> {
    let path = worktree_path(vault, repo, key);
    let branch = branch_for(key);
    let mut entries = all_entries(runner, project);
    if let Some(entry) = live_entry(runner, project, &mut entries, &path) {
        let held = entry.branch.unwrap_or(branch);
        if !is_ticket_branch(&held, key) {
            return Err(collision(&path, &held));
        }
        complete_preparation(runner, project, &path, copy)?;
        return Ok(Ensured {
            workspace: worktree_workspace(path, held),
            reused: true,
        });
    }
    // A host running the flow's external steps prepares its own checkout at the ticket path.
    if path.join(GIT_DIR_ENTRY).exists()
        && current_branch(runner, &path).as_deref() == Some(branch.as_str())
    {
        return Ok(Ensured {
            workspace: worktree_workspace(path, branch),
            reused: true,
        });
    }
    if let Some(holder) = entries
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch.as_str()))
    {
        return Err(EnsureError::BranchCheckedOutElsewhere {
            path: holder.path.clone(),
        });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let path_arg = path.to_string_lossy().to_string();
    if ref_exists(runner, project, &format!("{HEADS_REF_PREFIX}{branch}")) {
        git_checked_retrying(
            runner,
            sleeper,
            project,
            &[GIT_WORKTREE, GIT_ADD, &path_arg, &branch],
        )
    } else {
        // The dev flow's cleanup deletes the local branch: a later flow resumes what it pushed.
        let base = if ref_exists(runner, project, &format!("{REMOTES_ORIGIN_PREFIX}{branch}")) {
            format!("{ORIGIN_REMOTE}/{branch}")
        } else if let Some(own) = base.map(str::trim).filter(|own| !own.is_empty()) {
            let own_ref = format!("{REMOTES_ORIGIN_PREFIX}{own}");
            if !ref_exists(runner, project, &own_ref) {
                return Err(EnsureError::Git(format!(
                    "base branch `{own}` of {key} is not on origin"
                )));
            }
            format!("{ORIGIN_REMOTE}/{own}")
        } else {
            resolve_base(runner, project).map_err(EnsureError::Git)?
        };
        git_checked_retrying(
            runner,
            sleeper,
            project,
            &[
                GIT_WORKTREE,
                GIT_ADD,
                FLAG_NEW_BRANCH,
                &branch,
                &path_arg,
                &base,
            ],
        )
    }
    .map_err(EnsureError::Git)?;
    complete_preparation(runner, project, &path, copy)?;
    Ok(Ensured {
        workspace: worktree_workspace(path, branch),
        reused: false,
    })
}

fn pr_workspace(path: PathBuf, branch: &str) -> Workspace {
    Workspace {
        kind: WorkspaceKind::PrWorktree,
        path,
        branch: Some(branch.to_string()),
        name: None,
    }
}

/// Puts a clean, reused PR worktree back on `branch`, then fast-forwards it to `origin/<branch>`.
/// A detached HEAD holding commits that neither ref reaches is left as it is.
fn refresh_pr_worktree(
    runner: &dyn ProcessRunner,
    entries: &[WorktreeEntry],
    entry: &WorktreeEntry,
    branch: &str,
) -> Result<(), EnsureError> {
    let path = entry.path.as_path();
    let remote_branch = format!("{ORIGIN_REMOTE}/{branch}");
    if entry.branch.as_deref() != Some(branch) {
        if let Some(holder) = entries
            .iter()
            .find(|other| other.branch.as_deref() == Some(branch))
        {
            return Err(EnsureError::BranchCheckedOutElsewhere {
                path: holder.path.clone(),
            });
        }
        let local = format!("{HEADS_REF_PREFIX}{branch}");
        let has_local = ref_exists(runner, path, &local);
        let reachable = |reference: &str| {
            git_in_worktree(
                runner,
                path,
                &[GIT_MERGE_BASE, FLAG_IS_ANCESTOR, REV_HEAD, reference],
            )
            .is_ok()
        };
        if entry.detached && !reachable(&remote_branch) && !(has_local && reachable(&local)) {
            return Ok(());
        }
        let checkout: &[&str] = if has_local {
            &[GIT_CHECKOUT, branch]
        } else {
            &[
                GIT_CHECKOUT,
                FLAG_TRACK,
                FLAG_NEW_BRANCH,
                branch,
                &remote_branch,
            ]
        };
        git_in_worktree(runner, path, checkout).map_err(EnsureError::Git)?;
    }
    let _ = git_in_worktree(runner, path, &[GIT_MERGE, FLAG_FF_ONLY, &remote_branch]);
    Ok(())
}

/// Reuse or create the worktree of pull request `number` on `branch`, tracked from `origin/<branch>`.
/// Refuses, creating nothing, when the branch is checked out elsewhere.
pub fn ensure_pr_worktree(
    runner: &dyn ProcessRunner,
    project: &Path,
    vault: &Path,
    repo: &str,
    number: u64,
    branch: &str,
) -> Result<Ensured, EnsureError> {
    let path = pr_worktree_path(vault, repo, number);
    let _ = git(runner, project, &[GIT_FETCH, ORIGIN_REMOTE]);
    let lock = project_lock(project);
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut entries = all_entries(runner, project);
    if let Some(entry) = live_entry(runner, project, &mut entries, &path) {
        if modified_count(runner, &path) == 0 {
            refresh_pr_worktree(runner, &entries, &entry, branch)?;
        } else if let Some(held) = entry.branch.as_deref().filter(|held| *held != branch) {
            return Err(collision(&path, held));
        }
        return Ok(Ensured {
            workspace: pr_workspace(path, branch),
            reused: true,
        });
    }
    if let Some(holder) = entries
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch))
    {
        return Err(EnsureError::BranchCheckedOutElsewhere {
            path: holder.path.clone(),
        });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let path_arg = path.to_string_lossy().to_string();
    let remote_branch = format!("{ORIGIN_REMOTE}/{branch}");
    if ref_exists(runner, project, &format!("{HEADS_REF_PREFIX}{branch}")) {
        git_checked_retrying(
            runner,
            &std::thread::sleep,
            project,
            &[GIT_WORKTREE, GIT_ADD, &path_arg, branch],
        )
        .map_err(EnsureError::Git)?;
        let _ = git_in_worktree(runner, &path, &[GIT_MERGE, FLAG_FF_ONLY, &remote_branch]);
    } else {
        git_checked_retrying(
            runner,
            &std::thread::sleep,
            project,
            &[
                GIT_WORKTREE,
                GIT_ADD,
                FLAG_TRACK,
                FLAG_NEW_BRANCH,
                branch,
                &path_arg,
                &remote_branch,
            ],
        )
        .map_err(EnsureError::Git)?;
    }
    Ok(Ensured {
        workspace: pr_workspace(path, branch),
        reused: false,
    })
}

/// Detaches the PR worktree holding one of `branches`, so the main checkout can take it.
/// Refuses, touching nothing, when it is held, dirty or unpushed; other worktrees are ignored.
pub fn release_pr_worktree(
    runner: &dyn ProcessRunner,
    project: &Path,
    vault: &Path,
    repo: &str,
    branches: &[String],
    holder: &dyn Fn(&Path) -> Option<String>,
) -> Result<(), String> {
    for entry in all_entries(runner, project) {
        let Some(branch) = entry
            .branch
            .as_deref()
            .filter(|held| branches.iter().any(|wanted| wanted == held))
        else {
            continue;
        };
        if !is_pr_worktree(&entry.path, vault, repo) {
            continue;
        }
        if let Some(holder) = holder(&entry.path) {
            return Err(format!(
                "PR worktree is in use by {holder}: {}",
                entry.path.display()
            ));
        }
        let refused = |why: &str| {
            format!(
                "PR worktree fix is not pushed ({why}): {}",
                entry.path.display()
            )
        };
        if modified_count(runner, &entry.path) > 0 {
            return Err(refused("local changes"));
        }
        let range = format!("{ORIGIN_REMOTE}/{branch}..{REV_HEAD}");
        let ahead = git_in_worktree(runner, &entry.path, &[GIT_REV_LIST, FLAG_COUNT, &range])
            .map_err(|error| refused(&error))?;
        if ahead.stdout.trim() != NO_COMMIT_COUNT {
            return Err(refused("commits ahead of origin"));
        }
        git_in_worktree(runner, &entry.path, &[GIT_CHECKOUT, FLAG_DETACH])?;
    }
    Ok(())
}

/// Whether `path` is the [`pr_worktree_path`] of some pull request of `repo`.
fn is_pr_worktree(path: &Path, vault: &Path, repo: &str) -> bool {
    path.parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(PR_WORKTREE_DIR_PREFIX))
        .and_then(|number| number.parse().ok())
        .is_some_and(|number| {
            normalize_path(&pr_worktree_path(vault, repo, number)) == normalize_path(path)
        })
}

/// Whether `branch` is a non-empty valid git branch name in `dir`.
pub fn is_valid_branch_name(runner: &dyn ProcessRunner, dir: &Path, branch: &str) -> bool {
    !branch.is_empty()
        && git(runner, dir, &[GIT_CHECK_REF_FORMAT, FLAG_BRANCH, branch])
            .map(|output| output.success)
            .unwrap_or(false)
}

/// Remove a PR worktree when clean and pushed. The local branch is kept.
pub fn remove_pr_worktree(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    path: &Path,
    pr_branch: &str,
    provider_dirs: &[String],
) -> Result<Removed, RemoveError> {
    let branch = current_branch(runner, path).unwrap_or_else(|| pr_branch.to_string());
    ensure_clean_and_pushed(runner, project, path, Some(&branch), None)?;
    delete_worktree(runner, sleeper, project, path, None, false, provider_dirs)?;
    Ok(Removed { salvaged_ref: None })
}

/// The branch ticket `key` starts from when it is not the default one (a bug ticket), read from its note.
pub fn ticket_base(store: &aidp_tickets::store::TicketStore, key: &str) -> Option<String> {
    let (ticket, _, _) = store.get(key).ok()?;
    ticket.github?.base_branch
}

/// [`base_sha`] for a ticket that starts from `base` (a branch of `origin`).
pub fn base_sha_from(
    runner: &dyn ProcessRunner,
    project: &Path,
    path: &Path,
    base: Option<&str>,
) -> Result<String, String> {
    let Some(own) = base.map(str::trim).filter(|own| !own.is_empty()) else {
        return base_sha(runner, project, path);
    };
    let reference = format!("{ORIGIN_REMOTE}/{own}");
    let output = git_in_worktree(runner, path, &[GIT_MERGE_BASE, REV_HEAD, &reference])
        .or_else(|_| git_in_worktree(runner, path, &[GIT_REV_PARSE, REV_HEAD]))?;
    Ok(output.stdout.trim().to_string())
}

/// Commit the worktree branched from: the merge base with the default branch, else its HEAD.
pub fn base_sha(runner: &dyn ProcessRunner, project: &Path, path: &Path) -> Result<String, String> {
    let merge_base = resolve_base(runner, project)
        .ok()
        .and_then(|base| git_in_worktree(runner, path, &[GIT_MERGE_BASE, REV_HEAD, &base]).ok());
    let output = match merge_base {
        Some(output) => output,
        None => git_in_worktree(runner, path, &[GIT_REV_PARSE, REV_HEAD])?,
    };
    Ok(output.stdout.trim().to_string())
}

/// The worktree of `branch` when it is `feat/<KEY>` and that worktree exists.
pub fn existing_for_branch(
    runner: &dyn ProcessRunner,
    project: &Path,
    vault: &Path,
    repo: &str,
    branch: &str,
) -> Option<Workspace> {
    let key = branch.strip_prefix(BRANCH_PREFIX)?;
    safe_name::check(KEY_FIELD, key).ok()?;
    let wanted = normalize_path(&worktree_path(vault, repo, key));
    let entry = list(runner, project, vault)
        .into_iter()
        .find(|entry| normalize_path(&entry.path) == wanted)
        .filter(is_live)?;
    let held = entry.branch.unwrap_or_else(|| branch.to_string());
    is_ticket_branch(&held, key).then(|| worktree_workspace(entry.path, held))
}

/// Path of a scratch worktree: `<root>/<repo>/scratch-<name>/.worktree`.
pub fn scratch_path(vault: &Path, repo: &str, name: &str) -> PathBuf {
    worktrees_root(vault)
        .join(repo)
        .join(format!("{SCRATCH_DIR_PREFIX}{name}"))
        .join(WORKTREE_DIR)
}

/// Branch a scratch worktree works on.
pub fn scratch_branch_for(name: &str) -> String {
    format!("{SCRATCH_BRANCH_PREFIX}{name}")
}

fn scratch_workspace(path: PathBuf, name: &str) -> Workspace {
    Workspace {
        kind: WorkspaceKind::Scratch,
        path,
        branch: Some(scratch_branch_for(name)),
        name: Some(name.to_string()),
    }
}

/// Reuse or create the scratch worktree of `name` on `scratch/<name>`, branched from `origin/<default>`.
/// Fetches only when the worktree has to be created.
pub fn ensure_scratch(
    runner: &dyn ProcessRunner,
    project: &Path,
    vault: &Path,
    repo: &str,
    name: &str,
) -> Result<Ensured, EnsureError> {
    let path = scratch_path(vault, repo, name);
    let branch = scratch_branch_for(name);
    if !path.join(GIT_DIR_ENTRY).exists() {
        git_checked(runner, project, &[GIT_FETCH, ORIGIN_REMOTE]).map_err(EnsureError::Git)?;
    }
    let lock = project_lock(project);
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut entries = all_entries(runner, project);
    if let Some(entry) = live_entry(runner, project, &mut entries, &path) {
        let mut workspace = scratch_workspace(path, name);
        workspace.branch = entry.branch.or(workspace.branch);
        return Ok(Ensured {
            workspace,
            reused: true,
        });
    }
    if let Some(holder) = entries
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch.as_str()))
    {
        return Err(EnsureError::BranchCheckedOutElsewhere {
            path: holder.path.clone(),
        });
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let base = resolve_base(runner, project).map_err(EnsureError::Git)?;
    let path_arg = path.to_string_lossy().to_string();
    git_checked_retrying(
        runner,
        &std::thread::sleep,
        project,
        &[
            GIT_WORKTREE,
            GIT_ADD,
            FLAG_NEW_BRANCH,
            &branch,
            &path_arg,
            &base,
        ],
    )
    .map_err(EnsureError::Git)?;
    Ok(Ensured {
        workspace: scratch_workspace(path, name),
        reused: false,
    })
}

/// Refuse removal when `path` has uncommitted changes or commits not pushed or merged.
pub fn ensure_clean_and_pushed(
    runner: &dyn ProcessRunner,
    project: &Path,
    path: &Path,
    branch: Option<&str>,
    merged_oid: Option<&str>,
) -> Result<bool, RemoveError> {
    let top = git(runner, path, &[GIT_REV_PARSE, FLAG_SHOW_TOPLEVEL]).map_err(RemoveError::Git)?;
    if !top.success || normalize_path(Path::new(top.stdout.trim())) != normalize_path(path) {
        return Ok(false);
    }
    let dirty = |detail: String| RemoveError::Dirty {
        path: path.to_path_buf(),
        detail,
    };
    let status = git_in_worktree(runner, path, &[GIT_STATUS, FLAG_PORCELAIN]).map_err(dirty)?;
    if needs_salvage(&status.stdout) {
        return Err(dirty(REASON_LOCAL_CHANGES.to_string()));
    }
    if let Some(oid) = merged_oid {
        if let Ok(head) = git_in_worktree(runner, path, &[GIT_REV_PARSE, REV_HEAD]) {
            if head.stdout.trim() == oid {
                return Ok(true);
            }
        }
    }
    let range = match branch {
        Some(name) if ref_exists(runner, project, &format!("{REMOTES_ORIGIN_PREFIX}{name}")) => {
            Some((
                format!("{ORIGIN_REMOTE}/{name}..{REV_HEAD}"),
                REASON_COMMITS_AHEAD,
            ))
        }
        _ => default_start(runner, project).map(|name| {
            let base = if ref_exists(runner, project, &format!("{REMOTES_ORIGIN_PREFIX}{name}")) {
                format!("{ORIGIN_REMOTE}/{name}")
            } else {
                name
            };
            (format!("{base}..{REV_HEAD}"), REASON_UNPUSHED_COMMITS)
        }),
    };
    let Some((range, reason)) = range else {
        return Err(dirty(NO_DEFAULT_BRANCH_MESSAGE.to_string()));
    };
    let ahead =
        git_in_worktree(runner, path, &[GIT_REV_LIST, FLAG_COUNT, &range]).map_err(dirty)?;
    if ahead.stdout.trim() != NO_COMMIT_COUNT {
        return Err(dirty(reason.to_string()));
    }
    Ok(false)
}

/// True when `path` sits directly inside `<project>/<dir>/worktrees/` for `.aidp` or a provider.
pub fn is_managed_branch_worktree(project: &Path, path: &Path, provider_dirs: &[String]) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let wanted = normalize_path(parent);
    std::iter::once(AIDP_DIR)
        .chain(provider_dirs.iter().map(String::as_str))
        .any(|dir| normalize_path(&project.join(dir).join(BRANCH_WORKTREES_DIR)) == wanted)
}

fn is_commits_ahead_error(error: &RemoveError) -> bool {
    matches!(
        error,
        RemoveError::Dirty { detail, .. }
            if detail == REASON_COMMITS_AHEAD || detail == REASON_UNPUSHED_COMMITS
    )
}

/// Checks clean and pushed state, falling back to `merged_oid` only when commits are ahead.
fn resolve_force_branch(
    runner: &dyn ProcessRunner,
    project: &Path,
    path: &Path,
    branch: Option<&str>,
    merged_oid: &dyn Fn(&str) -> Option<String>,
) -> Result<bool, RemoveError> {
    match ensure_clean_and_pushed(runner, project, path, branch, None) {
        Ok(force) => Ok(force),
        Err(error) if is_commits_ahead_error(&error) => {
            let Some(oid) = branch.and_then(merged_oid) else {
                return Err(error);
            };
            ensure_clean_and_pushed(runner, project, path, branch, Some(&oid))
        }
        Err(error) => Err(error),
    }
}

/// Remove a scratch worktree when clean and pushed (or squash-merged), deleting its local branch.
/// Refuses with [`RemoveError::Dirty`] when local changes or unpushed commits exist.
pub fn release_scratch(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    workspace: &Workspace,
    provider_dirs: &[String],
    merged_oid: &dyn Fn(&str) -> Option<String>,
) -> Result<Removed, RemoveError> {
    let name = workspace.name.as_deref().unwrap_or_default();
    let branch = scratch_branch_for(name);
    let force_branch =
        resolve_force_branch(runner, project, &workspace.path, Some(&branch), merged_oid)?;
    delete_worktree(
        runner,
        sleeper,
        project,
        &workspace.path,
        Some(&branch),
        force_branch,
        provider_dirs,
    )?;
    Ok(Removed { salvaged_ref: None })
}

/// Remove a session-created worktree under `<project>/<dir>/worktrees/` when clean and pushed.
/// Falls back to `merged_oid` for squash merges; non-managed paths are ignored.
pub fn release_branch_worktree(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    path: &Path,
    branch: Option<&str>,
    provider_dirs: &[String],
    merged_oid: &dyn Fn(&str) -> Option<String>,
) -> Result<Option<String>, RemoveError> {
    if !is_managed_branch_worktree(project, path, provider_dirs) {
        return Ok(None);
    }
    let resolved = branch
        .map(str::to_string)
        .or_else(|| current_branch(runner, path));
    let force_branch =
        resolve_force_branch(runner, project, path, resolved.as_deref(), merged_oid)?;
    delete_worktree(
        runner,
        sleeper,
        project,
        path,
        resolved.as_deref(),
        force_branch,
        provider_dirs,
    )?;
    Ok(resolved)
}

fn wildcard_matches(pattern: &str, text: &str) -> bool {
    match pattern.split_once(WILDCARD) {
        None => pattern == text,
        Some((head, tail)) => {
            let Some(rest) = text.strip_prefix(head) else {
                return false;
            };
            (0..=rest.len())
                .filter(|index| rest.is_char_boundary(*index))
                .any(|index| wildcard_matches(tail, &rest[index..]))
        }
    }
}

/// Project-relative files a copy pattern designates. A wildcard is honoured in the last segment only.
fn expand_pattern(project: &Path, pattern: &str) -> Vec<String> {
    let (dir_part, file_part) = pattern.rsplit_once(SLASH).unwrap_or(("", pattern));
    if !file_part.contains(WILDCARD) {
        return vec![pattern.to_string()];
    }
    let Ok(read) = std::fs::read_dir(project.join(dir_part)) else {
        return Vec::new();
    };
    let mut found: Vec<String> = read
        .flatten()
        .filter_map(|item| item.file_name().into_string().ok())
        .filter(|name| wildcard_matches(file_part, name))
        .map(|name| {
            if dir_part.is_empty() {
                name
            } else {
                format!("{dir_part}{SLASH_STR}{name}")
            }
        })
        .collect();
    found.sort();
    found
}

/// Which of `relatives` git tracks, in one spawn; `None` when git fails or cannot run.
fn tracked_among(
    runner: &dyn ProcessRunner,
    project: &Path,
    relatives: &[String],
) -> Option<HashSet<String>> {
    let mut args = vec![GIT_LS_FILES, FLAG_NUL_SEPARATED, FLAG_END_OF_OPTIONS];
    args.extend(relatives.iter().map(String::as_str));
    let output = git(runner, project, &args).ok()?;
    if !output.success {
        return None;
    }
    Some(
        output
            .stdout
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

/// Copy each existing, untracked file matching `patterns` into the worktree, never overwriting.
fn copy_local_files(
    runner: &dyn ProcessRunner,
    project: &Path,
    worktree: &Path,
    patterns: &[String],
) -> Result<(), EnsureError> {
    let candidates: Vec<String> = patterns
        .iter()
        .flat_map(|pattern| expand_pattern(project, pattern))
        .filter(|relative| project.join(relative).is_file() && !worktree.join(relative).exists())
        .collect();
    if candidates.is_empty() {
        return Ok(());
    }
    let Some(tracked) = tracked_among(runner, project, &candidates) else {
        return Ok(());
    };
    for relative in candidates
        .iter()
        .filter(|relative| !tracked.contains(*relative))
    {
        let source = project.join(relative);
        let target = worktree.join(relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&source, &target)?;
    }
    Ok(())
}

/// Commit unsaved work and pin it under `refs/aidp-wip/<KEY>-<sha12>`, never pushing.
/// Returns `None` when nothing was worth saving.
pub fn salvage(
    runner: &dyn ProcessRunner,
    project: &Path,
    path: &Path,
    key: &str,
) -> Result<Option<String>, RemoveError> {
    safe_name::check(KEY_FIELD, key).map_err(|error| RemoveError::InvalidKey(error.to_string()))?;
    if !is_worktree_root(runner, path) {
        return Ok(None);
    }
    let status =
        git_checked(runner, path, &[GIT_STATUS, FLAG_PORCELAIN]).map_err(RemoveError::Git)?;
    if !needs_salvage(&status.stdout) {
        return Ok(None);
    }
    let message = format!("{WIP_COMMIT_PREFIX}{key}{WIP_COMMIT_SUFFIX}");
    git_checked(runner, path, &[GIT_ADD, FLAG_ALL]).map_err(RemoveError::Git)?;
    git_checked(
        runner,
        path,
        &[GIT_COMMIT, FLAG_NO_VERIFY, FLAG_MESSAGE, &message],
    )
    .map_err(RemoveError::Git)?;
    let head = git_checked(runner, path, &[GIT_REV_PARSE, REV_HEAD]).map_err(RemoveError::Git)?;
    let sha = head.stdout.trim().to_string();
    let short: String = sha.chars().take(WIP_SHA_LEN).collect();
    let reference = format!("{WIP_REF_PREFIX}{key}-{short}");
    git_checked(runner, project, &[GIT_UPDATE_REF, &reference, &sha]).map_err(RemoveError::Git)?;
    Ok(Some(reference))
}

/// Git's message for a path it has no worktree registered for; retrying cannot help.
const NOT_A_WORKTREE: &str = "is not a working tree";

/// Remove the empty `<KEY>/` folder left behind after removing `<KEY>/.worktree`.
fn remove_empty_parent(path: &Path) {
    if path.file_name().and_then(|name| name.to_str()) == Some(WORKTREE_DIR) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

/// Delete the worktree at `path` with retries, then its `branch` and any stale registration.
fn delete_worktree(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    path: &Path,
    branch: Option<&str>,
    force_branch: bool,
    provider_dirs: &[String],
) -> Result<(), RemoveError> {
    if !is_worktree_root(runner, path) {
        remove_stale(runner, sleeper, project, path, provider_dirs)?;
        remove_empty_parent(path);
        return Ok(());
    }
    let path_arg = path.to_string_lossy().to_string();
    let mut last_detail = String::new();
    let mut deleted = false;
    for attempt in 1..=REMOVE_ATTEMPTS {
        match git_checked(
            runner,
            project,
            &[GIT_WORKTREE, GIT_REMOVE, FLAG_FORCE, &path_arg],
        ) {
            Ok(_) => {
                deleted = true;
                break;
            }
            Err(detail) if detail.contains(NOT_A_WORKTREE) && !last_detail.is_empty() => {
                remove_dir_with_retries(path, sleeper, &|dir| std::fs::remove_dir_all(dir))?;
                deleted = true;
                break;
            }
            Err(detail) if detail.contains(NOT_A_WORKTREE) => {
                remove_stale(runner, sleeper, project, path, provider_dirs)?;
                remove_empty_parent(path);
                return Ok(());
            }
            Err(detail) => last_detail = detail,
        }
        if attempt < REMOVE_ATTEMPTS {
            sleeper(REMOVE_RETRY_DELAY * attempt);
        }
    }
    if !deleted {
        return Err(RemoveError::Locked {
            path: path.to_path_buf(),
            attempts: REMOVE_ATTEMPTS,
            detail: last_detail,
        });
    }
    if let Some(branch) = branch {
        let flag = if force_branch {
            FLAG_DELETE_FORCE
        } else {
            FLAG_DELETE_SAFE
        };
        match git(runner, project, &[GIT_BRANCH, flag, branch]) {
            Ok(output) if !output.success => {
                tracing::warn!(%branch, stderr = %output.stderr.trim(), "cannot delete local branch after worktree removal");
            }
            Err(error) => {
                tracing::warn!(%branch, %error, "cannot delete local branch after worktree removal");
            }
            Ok(_) => {}
        }
    }
    git_checked(runner, project, &[GIT_WORKTREE, GIT_PRUNE]).map_err(RemoveError::Git)?;
    remove_empty_parent(path);
    Ok(())
}

/// A directory that is no worktree: prune the repository's registrations, then delete the directory
/// when it is empty or holds only what the daemon copies in. The branch is kept.
fn remove_stale(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    path: &Path,
    provider_dirs: &[String],
) -> Result<(), RemoveError> {
    let _ = git(runner, project, &[GIT_WORKTREE, GIT_PRUNE]);
    if !path.exists() {
        return Ok(());
    }
    if !only_owned_leftovers(path, provider_dirs) {
        return Err(RemoveError::Stale {
            path: path.to_path_buf(),
        });
    }
    remove_dir_with_retries(path, sleeper, &|dir| std::fs::remove_dir_all(dir))
}

/// Deletes `path` through `delete`, retrying a locked directory (Windows `os error 32`, a handle
/// still open) [`REMOVE_ATTEMPTS`] times with [`REMOVE_RETRY_DELAY`] between attempts.
pub fn remove_dir_with_retries(
    path: &Path,
    sleeper: &dyn Fn(Duration),
    delete: &dyn Fn(&Path) -> std::io::Result<()>,
) -> Result<(), RemoveError> {
    let mut detail = String::new();
    for attempt in 1..=REMOVE_ATTEMPTS {
        match delete(path) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => detail = error.to_string(),
        }
        if attempt < REMOVE_ATTEMPTS {
            sleeper(REMOVE_RETRY_DELAY * attempt);
        }
    }
    Err(RemoveError::Locked {
        path: path.to_path_buf(),
        attempts: REMOVE_ATTEMPTS,
        detail,
    })
}

fn only_owned_leftovers(path: &Path, provider_dirs: &[String]) -> bool {
    let Ok(read) = std::fs::read_dir(path) else {
        return false;
    };
    read.flatten().all(|entry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        name == AIDP_DIR
            || provider_dirs.iter().any(|dir| dir == name.as_ref())
            || (name == GIT_DIR_ENTRY && entry.path().is_file())
    })
}

/// Refuse removal when dirty or unpushed, then delete the worktree and its branch.
/// Deleting is attempted [`REMOVE_ATTEMPTS`] times, calling `sleeper` between attempts.
pub fn remove(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    path: &Path,
    key: &str,
    provider_dirs: &[String],
) -> Result<Removed, RemoveError> {
    remove_with_merged_oid(runner, sleeper, project, path, key, None, provider_dirs)
}

/// Like [`remove`], allowing safe deletion when `HEAD` matches a merged PR `merged_oid`.
pub fn remove_with_merged_oid(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    project: &Path,
    path: &Path,
    key: &str,
    merged_oid: Option<&str>,
    provider_dirs: &[String],
) -> Result<Removed, RemoveError> {
    safe_name::check(KEY_FIELD, key).map_err(|error| RemoveError::InvalidKey(error.to_string()))?;
    let branch = branch_for(key);
    let force_branch = ensure_clean_and_pushed(runner, project, path, Some(&branch), merged_oid)?;
    delete_worktree(
        runner,
        sleeper,
        project,
        path,
        Some(&branch),
        force_branch,
        provider_dirs,
    )?;
    Ok(Removed { salvaged_ref: None })
}

/// Prune stale git worktree registrations of `project`.
pub fn prune_worktrees(runner: &dyn ProcessRunner, project: &Path) {
    let _ = git(runner, project, &[GIT_WORKTREE, GIT_PRUNE]);
}

/// Fetch-prune origin and delete local branches whose PR merged (exact SHA) or upstream is gone/merged.
/// Never touches protected branches (`main`, `master`, current) or any branch held by a worktree.
pub fn sweep_merged_branches(
    runner: &dyn ProcessRunner,
    project: &Path,
    merged_prs: &[(String, String)],
) -> Vec<String> {
    let _ = git(
        runner,
        project,
        &[GIT_FETCH, FLAG_PRUNE_REMOTE, ORIGIN_REMOTE],
    );
    let mut protected: HashSet<String> = [MAIN_BRANCH, MASTER_BRANCH]
        .into_iter()
        .map(str::to_string)
        .collect();
    let current_head = current_branch(runner, project);
    if let Some(head) = &current_head {
        protected.insert(head.clone());
    }
    for entry in all_entries(runner, project) {
        if let Some(branch) = entry.branch {
            protected.insert(branch);
        }
    }
    let default_name = default_start(runner, project);
    let default_base = default_name.as_deref().map(|name| {
        if ref_exists(runner, project, &format!("{REMOTES_ORIGIN_PREFIX}{name}")) {
            format!("{ORIGIN_REMOTE}/{name}")
        } else {
            name.to_string()
        }
    });
    let on_default = default_name
        .as_deref()
        .is_some_and(|name| current_head.as_deref() == Some(name));
    let Ok(output) = git(
        runner,
        project,
        &[GIT_FOR_EACH_REF, FLAG_REF_WITH_TRACK, HEADS_REF_PREFIX],
    ) else {
        return Vec::new();
    };
    if !output.success {
        return Vec::new();
    }
    let mut deleted = Vec::new();
    for line in output.stdout.lines() {
        let mut parts = line.split(TAB_CHAR);
        let (Some(name), Some(sha)) = (parts.next(), parts.next()) else {
            continue;
        };
        let track = parts.next().unwrap_or_default();
        if name.is_empty() || protected.contains(name) {
            continue;
        }
        let exact_merged = merged_prs
            .iter()
            .any(|(pr_branch, pr_oid)| pr_branch == name && pr_oid == sha);
        if exact_merged {
            if git(runner, project, &[GIT_BRANCH, FLAG_DELETE_FORCE, name])
                .is_ok_and(|res| res.success)
            {
                deleted.push(name.to_string());
            }
            continue;
        }
        let is_ancestor = default_base.as_deref().is_some_and(|base| {
            git(
                runner,
                project,
                &[GIT_MERGE_BASE, FLAG_IS_ANCESTOR, name, base],
            )
            .is_ok_and(|res| res.success)
        });
        if ((track.contains(UPSTREAM_GONE_MARKER) && on_default) || is_ancestor)
            && git(runner, project, &[GIT_BRANCH, FLAG_DELETE_SAFE, name])
                .is_ok_and(|res| res.success)
        {
            deleted.push(name.to_string());
        }
    }
    deleted
}

/// The branch a new worktree starts from by default: the one of origin, else a local `main` or `master`.
fn default_start(runner: &dyn ProcessRunner, project: &Path) -> Option<String> {
    let on_origin = resolve_base(runner, project)
        .ok()
        .and_then(|base| base.split_once(SLASH).map(|(_, name)| name.to_string()));
    on_origin.or_else(|| {
        [MAIN_BRANCH, MASTER_BRANCH]
            .into_iter()
            .find(|name| ref_exists(runner, project, &format!("{HEADS_REF_PREFIX}{name}")))
            .map(str::to_string)
    })
}

/// What a new `branch` starts from: its own version on origin, else `base`, else the default branch as
/// origin has it now, or as it is here when origin does not answer. True when `branch` is on origin.
fn new_branch_start(
    runner: &dyn ProcessRunner,
    project: &Path,
    branch: &str,
    base: Option<&str>,
) -> (String, bool) {
    let fetched =
        git(runner, project, &[GIT_FETCH, ORIGIN_REMOTE]).is_ok_and(|output| output.success);
    let on_origin =
        |name: &str| ref_exists(runner, project, &format!("{REMOTES_ORIGIN_PREFIX}{name}"));
    if on_origin(branch) {
        return (format!("{ORIGIN_REMOTE}/{branch}"), true);
    }
    if let Some(base) = base {
        return (base.to_string(), false);
    }
    let Some(name) = default_start(runner, project) else {
        return (REV_HEAD.to_string(), false);
    };
    let local = ref_exists(runner, project, &format!("{HEADS_REF_PREFIX}{name}"));
    if on_origin(&name) && (fetched || !local) {
        return (format!("{ORIGIN_REMOTE}/{name}"), false);
    }
    (name, false)
}

fn refs_under(runner: &dyn ProcessRunner, dir: &Path, prefix: &str) -> Vec<String> {
    git(runner, dir, &[GIT_FOR_EACH_REF, FLAG_REFNAME_SHORT, prefix])
        .ok()
        .filter(|output| output.success)
        .map(|output| {
            output
                .stdout
                .lines()
                .map(|line| line.trim().to_string())
                .filter(|name| !name.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The local branches of the repository at `dir`, the checked out one first, the rest sorted.
/// A folder that is not a repository yields `is_repo: false`.
pub fn list_branches(runner: &dyn ProcessRunner, dir: &Path) -> GitBranchesResponse {
    let inside = git(runner, dir, &[GIT_REV_PARSE, FLAG_IS_INSIDE_WORK_TREE])
        .map(|output| output.success)
        .unwrap_or(false);
    if !inside {
        return GitBranchesResponse {
            is_repo: false,
            current: None,
            branches: Vec::new(),
            remote_branches: Vec::new(),
            default_branch: None,
        };
    }
    let current = current_branch(runner, dir);
    let mut branches = refs_under(runner, dir, HEADS_REF_PREFIX);
    branches.sort();
    let remote_branches = refs_under(runner, dir, REMOTES_ORIGIN_PREFIX)
        .iter()
        .filter_map(|name| name.split_once(SLASH).map(|(_, name)| name.to_string()))
        .filter(|name| name != REV_HEAD && !branches.contains(name))
        .collect();
    if let Some(head) = &current {
        branches.retain(|name| name != head);
        branches.insert(0, head.clone());
    }
    GitBranchesResponse {
        is_repo: true,
        current,
        branches,
        remote_branches,
        default_branch: default_start(runner, dir),
    }
}

/// Local ignored files copied into a new worktree by default: the provider's, then the daemon's.
pub fn default_copy(provider: &dyn aidp_agents::AgentProvider) -> Vec<String> {
    let mut copy = provider.workspace_files();
    copy.push(AIDP_JSON_FILES.to_string());
    copy
}

/// Creates, or returns when it already exists, the worktree of `request.branch` at
/// `<repo toplevel>/<provider dir, else .aidp>/worktrees/<branch with / replaced by ->`.
pub fn create_branch_worktree(
    runner: &dyn ProcessRunner,
    request: &WorktreeCreateRequest,
    provider_dir: Option<&str>,
) -> Result<WorktreeCreateResponse, String> {
    let branch = request.branch.trim();
    let valid = is_valid_branch_name(runner, Path::new(&request.path), branch);
    if !valid {
        return Err(format!("invalid branch name: {branch}"));
    }
    let base = request
        .base
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty());
    if base.is_some_and(|base| base.starts_with('-')) {
        return Err("invalid base".to_string());
    }
    let toplevel = git_checked(
        runner,
        Path::new(&request.path),
        &[GIT_REV_PARSE, FLAG_SHOW_TOPLEVEL],
    )?;
    let project = PathBuf::from(toplevel.stdout.trim());
    let mut path = project
        .join(provider_dir.unwrap_or(AIDP_DIR))
        .join(BRANCH_WORKTREES_DIR);
    path.push(branch.replace(SLASH, "-"));
    let response = WorktreeCreateResponse {
        path: path.to_string_lossy().to_string(),
        branch: branch.to_string(),
    };
    let local_ref = format!("{HEADS_REF_PREFIX}{branch}");
    let start = (!ref_exists(runner, &project, &local_ref))
        .then(|| new_branch_start(runner, &project, branch, base));
    let lock = project_lock(&project);
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut entries = all_entries(runner, &project);
    if let Some(entry) = live_entry(runner, &project, &mut entries, &path) {
        let existing = entry
            .branch
            .as_deref()
            .map(|b| b.trim_start_matches(HEADS_REF_PREFIX));
        if existing.is_some_and(|existing| existing != branch) {
            return Err(format!("{BRANCH_DIR_COLLISION}: {}", path.display()));
        }
        return Ok(response);
    }
    std::fs::create_dir_all(path.parent().unwrap_or(&project)).map_err(|e| e.to_string())?;
    let path_arg = path.to_string_lossy().to_string();
    let sleeper = std::thread::sleep;
    let mut args = vec![GIT_WORKTREE, GIT_ADD];
    match &start {
        None => args.extend([path_arg.as_str(), branch]),
        Some((start, tracked)) => {
            args.extend((!tracked).then_some(FLAG_NO_TRACK));
            args.extend([FLAG_NEW_BRANCH, branch, path_arg.as_str(), start.as_str()]);
        }
    }
    git_checked_retrying(runner, &sleeper, &project, &args)?;
    try_hydrate_unity_worktree(runner, &project, &path);
    Ok(response)
}

fn try_hydrate_unity_worktree(runner: &dyn ProcessRunner, project: &Path, worktree: &Path) {
    if !aidp_unity::project::is_unity_project(worktree) {
        return;
    }
    let git_common_dir = match aidp_unity::cow::resolve_git_common_dir(runner, project) {
        Ok(dir) => dir,
        Err(err) => {
            tracing::warn!(
                worktree = %worktree.display(),
                error = %err,
                "unity cow: cannot resolve git common dir"
            );
            return;
        }
    };
    let golden = aidp_unity::cow::golden_root(&git_common_dir, None);
    if !golden
        .join(aidp_unity::models::constants::cow::GOLDEN_META_FILE)
        .is_file()
    {
        return;
    }
    if let Err(err) = aidp_unity::cow::hydrate(runner, worktree, &git_common_dir, None, false) {
        tracing::warn!(
            worktree = %worktree.display(),
            error = %err,
            "unity cow hydrate failed"
        );
    }
}

#[cfg(test)]
#[path = "../tests/unit/worktrees_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/worktrees_git_tests.rs"]
mod worktrees_git_tests;

//! Post-stage write-scope guard: finds files a stage changed outside its scope and restores them.

use crate::models::constants::agent_jobs::HOST_SESSION_DIR;
use crate::models::constants::git_lock::{
    ABSOLUTE_GIT_DIR_FLAG, INDEX_LOCK_FILE, LOCK_ATTEMPTS, LOCK_FILE_MARKER, LOCK_PATH_QUOTE,
    LOCK_RETRY_DELAY, SECONDS_PER_MINUTE, STALE_LOCK_AGE,
};
use crate::models::constants::task_scope::{
    HEAD_REF, NUL_SEPARATED_FLAG, PORCELAIN_FLAG, REV_PARSE_ARG, STATUS_ARG, UNITY_EDITOR_OWNED,
    UNTRACKED_ALL_FLAG,
};
use crate::models::scope_baseline::ScopeBaseline;
use crate::models::scope_verdict::ScopeVerdict;
use crate::models::task_scope_verdict::TaskScopeVerdict;
use crate::models::task_write_baseline::TaskWriteBaseline;
use crate::worktrees::is_lock_contention;
use aidp_core::git::Git;
use aidp_core::models::constants::scope::{MODE_CUSTOM, MODE_STAGE_DIR_ONLY};
use aidp_core::plan::normalize_plan_path;
use aidp_core::process_runner::{ProcessRunner, ProcessSpec};
use aidp_core::scope::{classify, ScopeRules};
use aidp_core::tool_client::{checked, ToolError};
use aidp_util::programs::GIT_PROGRAM;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

const CAT_FILE_ARG: &str = "cat-file";
const EXISTS_FLAG: &str = "-e";
const CHECKOUT_ARG: &str = "checkout";
const REMOVE_ARG: &str = "rm";
const FORCE_FLAG: &str = "-f";
const CACHED_FLAG: &str = "--cached";
const QUIET_FLAG: &str = "-q";
const IGNORE_UNMATCH_FLAG: &str = "--ignore-unmatch";
const PATH_SEPARATOR_ARG: &str = "--";
const REVISION_PATH_SEPARATOR: char = ':';
const NOT_A_REPOSITORY: &str = "not a git repository";
const UNKNOWN_REVISION: &str = "unknown revision";
const GIT_PATH_SEPARATOR: char = '/';
const WINDOWS_PATH_SEPARATOR: char = '\\';

/// The folder a guard leaves alone, as git prints it: the vault root when it lives inside the
/// workspace (aidp writes its notes there meanwhile), else the run directory when it does.
pub fn write_exemption(
    workspace: &Path,
    run_dir: &Path,
    vault_root: Option<&Path>,
) -> Option<String> {
    vault_root
        .and_then(|vault| relative_git_path(workspace, vault))
        .or_else(|| relative_git_path(workspace, run_dir))
}

fn relative_git_path(workspace: &Path, inner: &Path) -> Option<String> {
    let relative = inner.strip_prefix(workspace).ok()?;
    let text = relative
        .to_string_lossy()
        .replace(WINDOWS_PATH_SEPARATOR, &GIT_PATH_SEPARATOR.to_string());
    (!text.is_empty()).then_some(text)
}

/// True when `rules` let a stage write repository files: `stage_dir_only` and an empty `custom`
/// allow-list do not. An unknown mode counts as a writer.
pub fn allows_repo_writes(rules: &ScopeRules) -> bool {
    match rules.mode.as_str() {
        MODE_STAGE_DIR_ONLY => false,
        MODE_CUSTOM => !rules.allowed.is_empty(),
        _ => true,
    }
}

/// True for the host session folder and for the exempt folder, anything under them, and a folder
/// entry git collapsed around them (`.aidp/` when the whole folder is untracked).
pub(crate) fn is_exempt(path: &str, exempt_prefix: Option<&str>) -> bool {
    is_under(path, HOST_SESSION_DIR) || exempt_prefix.is_some_and(|prefix| is_under(path, prefix))
}

pub use aidp_unity::project::is_unity_project;

/// True when `path` is one the Unity editor rewrites by itself (the `UNITY_EDITOR_OWNED` list).
pub fn is_unity_editor_owned(path: &str) -> bool {
    UNITY_EDITOR_OWNED.iter().any(|entry| {
        if let Some(suffix) = entry.strip_prefix('*') {
            path.ends_with(suffix)
        } else if entry.ends_with(GIT_PATH_SEPARATOR) {
            path.starts_with(entry)
        } else {
            path == *entry
        }
    })
}

/// True when `workspace` is a Unity project and `path` is a file the editor rewrites by itself.
fn is_editor_owned(workspace: &Path, path: &str) -> bool {
    is_unity_project(workspace) && is_unity_editor_owned(path)
}

fn is_under(path: &str, prefix: &str) -> bool {
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(GIT_PATH_SEPARATOR))
        || (path.ends_with(GIT_PATH_SEPARATOR) && prefix.starts_with(path))
}

/// Records HEAD and the paths already dirty, before the stage runs. `exempt_prefix` is left alone.
pub fn snapshot(
    workspace: &Path,
    git: &dyn Git,
    exempt_prefix: Option<&str>,
) -> Result<ScopeBaseline, ToolError> {
    let head = git.head(workspace);
    let dirty_paths = match head.as_deref() {
        Some(commit) => git.changed(workspace, commit)?.into_iter().collect(),
        None => Default::default(),
    };
    Ok(ScopeBaseline {
        head,
        dirty_paths,
        exempt_prefix: exempt_prefix.map(str::to_string),
    })
}

/// Restores every file the stage changed outside `stage_rules` and reports them.
/// Without a baseline HEAD nothing can be compared, so the verdict is clean.
pub fn verify(
    baseline: &ScopeBaseline,
    stage_rules: &ScopeRules,
    workspace: &Path,
    git: &dyn Git,
    runner: &dyn ProcessRunner,
) -> anyhow::Result<ScopeVerdict> {
    let Some(head) = baseline.head.as_deref() else {
        return Ok(ScopeVerdict::default());
    };
    let touched: Vec<String> = git
        .changed(workspace, head)?
        .into_iter()
        .filter(|path| !baseline.dirty_paths.contains(path))
        .filter(|path| !is_exempt(path, baseline.exempt_prefix.as_deref()))
        .filter(|path| !is_editor_owned(workspace, path))
        .collect();
    let rules = [(String::new(), stage_rules.clone())];
    let mut verdict = ScopeVerdict::default();
    for violation in classify(&touched, &rules) {
        restore_file(
            workspace,
            head,
            &violation.path,
            runner,
            &std::thread::sleep,
        )?;
        verdict.restored.push(violation.path.clone());
        verdict.violations.push(violation.path);
    }
    Ok(verdict)
}

/// Records HEAD, plus the content and hash of every dirty path, before a plan task runs.
/// `exempt_prefix` is left alone.
pub fn capture_task_baseline(
    worktree: &Path,
    runner: &dyn ProcessRunner,
    exempt_prefix: Option<&str>,
) -> Result<TaskWriteBaseline, ToolError> {
    let mut hashes = BTreeMap::new();
    let mut contents = BTreeMap::new();
    let mut unreadable = BTreeSet::new();
    for (path, read) in dirty_contents(worktree, runner, exempt_prefix)? {
        hashes.insert(path.clone(), content_hash(&read));
        match read {
            Ok(bytes) => {
                contents.insert(path, bytes);
            }
            Err(error) => {
                tracing::warn!(%path, %error, "unreadable before the task: it will not be restored");
                unreadable.insert(path);
            }
        }
    }
    Ok(TaskWriteBaseline {
        head: current_head(worktree, runner)?,
        hashes,
        contents,
        unreadable,
        exempt_prefix: exempt_prefix.map(str::to_string),
    })
}

/// Paths whose presence or content differs from `baseline`, as git prints them.
pub fn changed_since(
    worktree: &Path,
    baseline: &TaskWriteBaseline,
    runner: &dyn ProcessRunner,
) -> Result<Vec<String>, ToolError> {
    let current: BTreeMap<String, Option<u64>> =
        dirty_contents(worktree, runner, baseline.exempt_prefix.as_deref())?
            .into_iter()
            .map(|(path, read)| (path, content_hash(&read)))
            .collect();
    let mut changed: BTreeSet<String> = current
        .iter()
        .filter(|(path, hash)| baseline.hashes.get(*path) != Some(*hash))
        .map(|(path, _)| path.clone())
        .collect();
    changed.extend(
        baseline
            .hashes
            .keys()
            .filter(|path| !current.contains_key(*path))
            .cloned(),
    );
    Ok(changed.into_iter().collect())
}

/// Flags every changed path that is a shared file or is neither a task file nor an allowed extra.
pub fn verify_task_writes(
    changed: &[String],
    task_files: &[String],
    allowed_extra: &[String],
    shared_files: &[String],
) -> TaskScopeVerdict {
    let owned = normalized_set(task_files.iter().chain(allowed_extra));
    let shared = normalized_set(shared_files.iter());
    let violations = changed
        .iter()
        .filter(|path| {
            let key = normalize_plan_path(path);
            shared.contains(&key) || !owned.contains(&key)
        })
        .cloned()
        .collect();
    TaskScopeVerdict { violations }
}

/// Restores only the violating paths, leaving sibling work alone: a path dirty before the task
/// gets its pre-task content back, any other path goes back to the baseline HEAD.
pub fn restore_task_violations(
    worktree: &Path,
    violations: &[String],
    baseline: &TaskWriteBaseline,
    runner: &dyn ProcessRunner,
) -> anyhow::Result<()> {
    for path in violations {
        if baseline.unreadable.contains(path) {
            tracing::warn!(%path, "not restored: its content before the task could not be read");
        } else if let Some(content) = baseline.contents.get(path) {
            restore_content(worktree, path, content.as_deref())?;
        } else if let Some(head) = baseline.head.as_deref() {
            restore_file(worktree, head, path, runner, &std::thread::sleep)?;
        }
    }
    Ok(())
}

/// Paths changed by both tasks, as spelled in `first`, for tasks whose windows overlapped.
pub fn overlapping_writes(first: &[String], second: &[String]) -> Vec<String> {
    let other = normalized_set(second.iter());
    first
        .iter()
        .filter(|path| other.contains(&normalize_plan_path(path)))
        .cloned()
        .collect()
}

fn normalized_set<'a>(paths: impl Iterator<Item = &'a String>) -> BTreeSet<String> {
    paths.map(|path| normalize_plan_path(path)).collect()
}

/// `None` outside a repository or before the first commit; any other git failure is an error.
fn current_head(worktree: &Path, runner: &dyn ProcessRunner) -> Result<Option<String>, ToolError> {
    let spec = git_spec(worktree).args([REV_PARSE_ARG, HEAD_REF]);
    match checked(runner, &spec) {
        Ok(stdout) => Ok(Some(String::from_utf8_lossy(&stdout).trim().to_string())),
        Err(ToolError::Failed { stderr, .. })
            if stderr.contains(NOT_A_REPOSITORY) || stderr.contains(UNKNOWN_REVISION) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Bytes of every dirty path; `None` marks a path missing from disk, an error one that cannot be read.
#[expect(clippy::type_complexity, reason = "private map with one caller")]
fn dirty_contents(
    worktree: &Path,
    runner: &dyn ProcessRunner,
    exempt_prefix: Option<&str>,
) -> Result<BTreeMap<String, std::io::Result<Option<Vec<u8>>>>, ToolError> {
    Ok(dirty_paths(worktree, runner)?
        .into_iter()
        .filter(|path| !is_exempt(path, exempt_prefix))
        .filter(|path| !is_editor_owned(worktree, path))
        .map(|path| {
            let read = match std::fs::read(worktree.join(&path)) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(error) => Err(error),
            };
            (path, read)
        })
        .collect())
}

/// Writes `content` back to `path`, or deletes the file when it was missing before.
fn restore_content(worktree: &Path, path: &str, content: Option<&[u8]>) -> anyhow::Result<()> {
    let target = worktree.join(path);
    match content {
        Some(bytes) => Ok(std::fs::write(target, bytes)?),
        None => match std::fs::remove_file(target) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        },
    }
}

/// `None` for a path that is missing or cannot be read.
fn content_hash(read: &std::io::Result<Option<Vec<u8>>>) -> Option<u64> {
    read.as_ref().ok()?.as_deref().map(hash_bytes)
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// Dirty paths of the worktree, a rename listed under its new path only; none outside a repository.
fn dirty_paths(worktree: &Path, runner: &dyn ProcessRunner) -> Result<Vec<String>, ToolError> {
    let spec = git_spec(worktree).args([
        STATUS_ARG,
        PORCELAIN_FLAG,
        NUL_SEPARATED_FLAG,
        UNTRACKED_ALL_FLAG,
    ]);
    let stdout = match checked(runner, &spec) {
        Ok(stdout) => stdout,
        Err(ToolError::Failed { stderr, .. }) if stderr.contains(NOT_A_REPOSITORY) => {
            return Ok(Vec::new())
        }
        Err(error) => return Err(error),
    };
    Ok(
        aidp_core::git::parse_porcelain_z(&String::from_utf8_lossy(&stdout))
            .into_iter()
            .map(|entry| entry.path)
            .collect(),
    )
}

/// Puts `path` back to its baseline content, or deletes it when it did not exist then.
fn restore_file(
    workspace: &Path,
    head: &str,
    path: &str,
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
) -> anyhow::Result<()> {
    if existed_at(workspace, head, path, runner)? {
        let checkout = git_spec(workspace).args([CHECKOUT_ARG, head, PATH_SEPARATOR_ARG, path]);
        return run_checked(runner, sleeper, &checkout);
    }
    let unindex = git_spec(workspace).args([
        REMOVE_ARG,
        CACHED_FLAG,
        FORCE_FLAG,
        QUIET_FLAG,
        IGNORE_UNMATCH_FLAG,
        PATH_SEPARATOR_ARG,
        path,
    ]);
    run_checked(runner, sleeper, &unindex)?;
    match std::fs::remove_file(workspace.join(path)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// Whether `path` is tracked in the `head` commit.
fn existed_at(
    workspace: &Path,
    head: &str,
    path: &str,
    runner: &dyn ProcessRunner,
) -> anyhow::Result<bool> {
    let object = format!("{head}{REVISION_PATH_SEPARATOR}{path}");
    let spec = git_spec(workspace).args([CAT_FILE_ARG, EXISTS_FLAG, object.as_str()]);
    Ok(runner.output(&spec)?.status.success())
}

fn git_spec(workspace: &Path) -> ProcessSpec {
    ProcessSpec::new(GIT_PROGRAM).cwd(workspace)
}

/// Runs `spec`, retried a bounded number of times while git reports a held lock.
/// A lock still held afterwards and older than `STALE_LOCK_AGE` is named; it is never deleted.
fn run_checked(
    runner: &dyn ProcessRunner,
    sleeper: &dyn Fn(Duration),
    spec: &ProcessSpec,
) -> anyhow::Result<()> {
    let mut attempt = 1;
    loop {
        let output = runner.output(spec)?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let contended = is_lock_contention(&stderr);
        if contended && attempt < LOCK_ATTEMPTS {
            sleeper(LOCK_RETRY_DELAY * attempt);
            attempt += 1;
            continue;
        }
        if let Some((lock, age)) = contended
            .then(|| stale_lock(runner, spec, &stderr))
            .flatten()
        {
            let name = lock
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| INDEX_LOCK_FILE.to_string());
            anyhow::bail!("stale {name} since {}: {}", format_age(age), lock.display());
        }
        anyhow::bail!("{} {} failed: {stderr}", spec.program, spec.args.join(" "));
    }
}

/// The lock git complained about, with its age, when it is older than `STALE_LOCK_AGE`.
fn stale_lock(
    runner: &dyn ProcessRunner,
    spec: &ProcessSpec,
    stderr: &str,
) -> Option<(PathBuf, Duration)> {
    let named = locked_path(stderr).map(|lock| match &spec.cwd {
        Some(cwd) if lock.is_relative() => cwd.join(lock),
        _ => lock,
    });
    let lock = named.or_else(|| index_lock_path(runner, spec))?;
    let age = std::fs::metadata(&lock)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()?;
    (age >= STALE_LOCK_AGE).then_some((lock, age))
}

/// The lock file named in git's error (`Unable to create '<path>': File exists`).
fn locked_path(stderr: &str) -> Option<PathBuf> {
    stderr
        .split(LOCK_PATH_QUOTE)
        .find(|part| part.ends_with(LOCK_FILE_MARKER))
        .map(PathBuf::from)
}

/// `<git-dir>/index.lock` of the repository `spec` runs in.
fn index_lock_path(runner: &dyn ProcessRunner, spec: &ProcessSpec) -> Option<PathBuf> {
    let cwd = spec.cwd.as_deref()?;
    let output = runner
        .output(&git_spec(cwd).args([REV_PARSE_ARG, ABSOLUTE_GIT_DIR_FLAG]))
        .ok()?;
    let git_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (output.status.success() && !git_dir.is_empty())
        .then(|| PathBuf::from(git_dir).join(INDEX_LOCK_FILE))
}

fn format_age(age: Duration) -> String {
    let seconds = age.as_secs();
    format!(
        "{}m{:02}s",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

#[cfg(test)]
#[path = "../../tests/unit/scope_guard_tests.rs"]
mod tests;

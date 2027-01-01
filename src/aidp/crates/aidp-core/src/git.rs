//! The one substitutable point of contact with the `git` binary: [`GitCli`]
//! spawns it, [`GitRunner`] goes through a given runner, [`RecordingGit`] fakes it for tests.

#[cfg(any(test, feature = "testing"))]
use aidp_util::sync::lock;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "testing"))]
use std::sync::atomic::Ordering;

use crate::gitlog::parse_log;
use crate::models::constants::git::{
    ABBREV_REF_FLAG, COMMITTER_DATE_FORMAT_FLAG, DIFF, HEAD_REF, IS_INSIDE_WORK_TREE_FLAG,
    LAST_ONE_FLAG, LIST, LOG, LOG_FORMAT_FLAG, NAME_ONLY_FLAG, PATH_SEPARATOR_ARG, PORCELAIN_FLAG,
    REV_PARSE, WORKTREE, WORKTREE_LINE_PREFIX,
};
use crate::models::git::Commit;
use crate::models::porcelain_entry::PorcelainEntry;
use crate::models::port::SharedPort;
use crate::process_runner::ProcessRunner;
use crate::tool_client::{ToolClient, ToolError};
use aidp_util::paths::to_forward_slashes;

#[cfg(any(test, feature = "testing"))]
pub use crate::models::git::{GitCallCounts, RecordingGit};

/// Every git read this crate's production code needs, behind one port.
pub trait Git: SharedPort {
    /// `git rev-parse HEAD`. `None` on any failure.
    fn head(&self, workspace: &Path) -> Option<String>;

    /// `git rev-parse --abbrev-ref HEAD`. `None` on any failure.
    fn branch(&self, workspace: &Path) -> Option<String>;

    /// `git log -n<n> [--since=<since>] --format=%H%x1f%s%x1f%aI --name-only`.
    fn log(&self, workspace: &Path, n: usize, since: Option<&str>) -> anyhow::Result<Vec<Commit>>;

    /// Every path `workspace` has changed relative to `base`, combining
    /// committed diff and working-tree status.
    fn changed(&self, workspace: &Path, base: &str) -> Result<Vec<String>, ToolError>;

    /// The file's most recent commit timestamp (RFC3339, committer date), or
    /// `None` for anything short of a clean success with non-empty output.
    fn last_commit_date(&self, workspace: &Path, file: &str) -> Option<String>;

    /// Whether `workspace` is usable as a git working tree at all.
    fn is_usable(&self, workspace: &Path) -> bool;

    /// Linked worktrees registered for the repository at `workspace`,
    /// excluding `workspace` itself. Empty on any failure.
    fn worktree_list(&self, workspace: &Path) -> Vec<PathBuf>;
}

/// The entries of `git status --porcelain -z`: paths as written, never quoted or escaped. A rename
/// or copy entry is followed by its origin path.
pub fn parse_porcelain_z(raw: &str) -> Vec<PorcelainEntry> {
    let mut entries = Vec::new();
    let mut fields = raw.split('\0');
    while let Some(field) = fields.next() {
        let Some((code, path)) = field
            .split_at_checked(2)
            .and_then(|(code, rest)| rest.strip_prefix(' ').map(|path| (code, path)))
        else {
            continue;
        };
        let orig_path = code
            .contains(['R', 'C'])
            .then(|| fields.next().map(str::to_string))
            .flatten();
        entries.push(PorcelainEntry {
            code: code.to_string(),
            path: path.to_string(),
            orig_path,
        });
    }
    entries
}

/// Tracked paths with an unstaged change of more than a carriage return at end of line, in one call.
pub fn unstaged_non_eol_changes(git: &ToolClient) -> Result<HashSet<String>, ToolError> {
    let raw = git.raw(&[DIFF, "--ignore-cr-at-eol", NAME_ONLY_FLAG, "-z"])?;
    Ok(raw
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

/// Every path changed relative to `base`, committed (`git diff --name-only`) or not
/// (`git status`, gitignored files left out, a rename as its new path); `capture` runs `git`.
pub(crate) fn changed_with(
    workspace: &Path,
    base: &str,
    capture: impl Fn(&Path, &[&str]) -> Result<String, ToolError>,
) -> Result<Vec<String>, ToolError> {
    let mut set = BTreeSet::new();

    // LOC-27: `base` reaches git as an argument; refuse anything that is not a
    // plain commit id so it can never be parsed as an option (`--output=x`).
    if let Err(e) = validate_base_sha(base) {
        tracing::warn!(error = %e, "rejected base sha");
        return Err(ToolError::Failed {
            command: "git diff".to_string(),
            stderr: e,
        });
    }

    let diff = capture(workspace, &["diff", "--name-only", "-z", base, "--"])?;
    for path in diff.split('\0').filter(|path| !path.is_empty()) {
        set.insert(to_forward_slashes(path));
    }

    let status = capture(
        workspace,
        &["status", "--porcelain", "-z", "--untracked-files=all"],
    )?;
    for entry in parse_porcelain_z(&status) {
        set.insert(to_forward_slashes(&entry.path));
    }

    Ok(set.into_iter().collect())
}

/// LOC-27: a base revision must be 7-64 ASCII hex characters (an abbreviated
/// or full SHA-1/SHA-256 commit id). Anything else is refused, naming it.
pub(crate) fn validate_base_sha(base: &str) -> Result<(), String> {
    let ok = (7..=64).contains(&base.len()) && base.bytes().all(|b| b.is_ascii_hexdigit());
    if ok {
        Ok(())
    } else {
        Err(format!(
            "invalid base revision {base:?}: expected 7-64 hex characters"
        ))
    }
}

/// Run `git <args>` in `workspace`, returning stdout on success, `None` on
/// any failure or empty output. Trims only the trailing newline: a porcelain
/// status line may start with a significant space.
fn run_git_capture(runner: &dyn ProcessRunner, workspace: &Path, args: &[&str]) -> Option<String> {
    ToolClient::git(runner, workspace).optional(args)
}

/// The branch checked out where `git` runs; `None` on a detached HEAD.
pub fn current_branch(git: &ToolClient) -> Result<Option<String>, ToolError> {
    let name = git.text(&[REV_PARSE, ABBREV_REF_FLAG, HEAD_REF])?;
    Ok((!name.is_empty() && name != HEAD_REF).then_some(name))
}

/// The commit `HEAD` names where `git` runs.
pub fn head_commit(git: &ToolClient) -> Result<String, ToolError> {
    git.text(&[REV_PARSE, HEAD_REF])
}

/// Every method is one `git` run through the given runner.
pub struct GitRunner<'a>(pub &'a dyn ProcessRunner);

impl Git for GitRunner<'_> {
    fn head(&self, workspace: &Path) -> Option<String> {
        head_commit(&ToolClient::git(self.0, workspace)).ok()
    }

    fn branch(&self, workspace: &Path) -> Option<String> {
        current_branch(&ToolClient::git(self.0, workspace))
            .ok()
            .map(|name| name.unwrap_or_else(|| HEAD_REF.to_string()))
    }

    fn log(&self, workspace: &Path, n: usize, since: Option<&str>) -> anyhow::Result<Vec<Commit>> {
        let mut args: Vec<String> = vec![
            LOG.to_string(),
            format!("-n{n}"),
            LOG_FORMAT_FLAG.to_string(),
            NAME_ONLY_FLAG.to_string(),
        ];
        if let Some(s) = since {
            args.push(format!("--since={s}"));
        }
        let raw = ToolClient::git(self.0, workspace)
            .raw(&args)
            .map_err(|error| anyhow::anyhow!("{error} (in {})", workspace.display()))?;
        Ok(parse_log(&raw))
    }

    fn changed(&self, workspace: &Path, base: &str) -> Result<Vec<String>, ToolError> {
        changed_with(workspace, base, |directory, args| {
            ToolClient::git(self.0, directory).raw(args)
        })
    }

    fn last_commit_date(&self, workspace: &Path, file: &str) -> Option<String> {
        run_git_capture(
            self.0,
            workspace,
            &[
                LOG,
                LAST_ONE_FLAG,
                COMMITTER_DATE_FORMAT_FLAG,
                PATH_SEPARATOR_ARG,
                file,
            ],
        )
    }

    fn is_usable(&self, workspace: &Path) -> bool {
        ToolClient::git(self.0, workspace).succeeds(&[REV_PARSE, IS_INSIDE_WORK_TREE_FLAG])
    }

    fn worktree_list(&self, workspace: &Path) -> Vec<PathBuf> {
        let Some(text) = run_git_capture(self.0, workspace, &[WORKTREE, LIST, PORCELAIN_FLAG])
        else {
            return Vec::new();
        };
        let root_canon = workspace
            .canonicalize()
            .unwrap_or_else(|_| workspace.to_path_buf());
        text.lines()
            .filter_map(|line| line.strip_prefix(WORKTREE_LINE_PREFIX))
            .map(|p| PathBuf::from(p.trim()))
            .filter(|p| {
                let canon = p.canonicalize().unwrap_or_else(|_| p.clone());
                canon != root_canon
            })
            .collect()
    }
}

/// The real adapter: [`GitRunner`] over the runner of the host.
pub struct GitCli;

impl Git for GitCli {
    fn head(&self, workspace: &Path) -> Option<String> {
        GitRunner(&*crate::host_runner::current()).head(workspace)
    }

    fn branch(&self, workspace: &Path) -> Option<String> {
        GitRunner(&*crate::host_runner::current()).branch(workspace)
    }

    fn log(&self, workspace: &Path, n: usize, since: Option<&str>) -> anyhow::Result<Vec<Commit>> {
        GitRunner(&*crate::host_runner::current()).log(workspace, n, since)
    }

    fn changed(&self, workspace: &Path, base: &str) -> Result<Vec<String>, ToolError> {
        GitRunner(&*crate::host_runner::current()).changed(workspace, base)
    }

    fn last_commit_date(&self, workspace: &Path, file: &str) -> Option<String> {
        GitRunner(&*crate::host_runner::current()).last_commit_date(workspace, file)
    }

    fn is_usable(&self, workspace: &Path) -> bool {
        GitRunner(&*crate::host_runner::current()).is_usable(workspace)
    }

    fn worktree_list(&self, workspace: &Path) -> Vec<PathBuf> {
        GitRunner(&*crate::host_runner::current()).worktree_list(workspace)
    }
}

#[cfg(any(test, feature = "testing"))]
impl Git for RecordingGit {
    fn head(&self, _workspace: &Path) -> Option<String> {
        self.calls.head.fetch_add(1, Ordering::SeqCst);
        self.head_value.clone()
    }

    fn branch(&self, _workspace: &Path) -> Option<String> {
        self.calls.branch.fetch_add(1, Ordering::SeqCst);
        self.branch_value.clone()
    }

    fn log(
        &self,
        _workspace: &Path,
        _n: usize,
        _since: Option<&str>,
    ) -> anyhow::Result<Vec<Commit>> {
        self.calls.log.fetch_add(1, Ordering::SeqCst);
        Ok(self.log_value.clone())
    }

    fn changed(&self, _workspace: &Path, _base: &str) -> Result<Vec<String>, ToolError> {
        self.calls.changed.fetch_add(1, Ordering::SeqCst);
        match &self.changed_error {
            Some(stderr) => Err(ToolError::Failed {
                command: "git diff".to_string(),
                stderr: stderr.clone(),
            }),
            None => Ok(self.changed_value.clone()),
        }
    }

    fn last_commit_date(&self, _workspace: &Path, file: &str) -> Option<String> {
        self.calls.last_commit_date.fetch_add(1, Ordering::SeqCst);
        lock(&self.last_commit_dates).get(file).cloned()
    }

    fn is_usable(&self, _workspace: &Path) -> bool {
        self.calls.is_usable.fetch_add(1, Ordering::SeqCst);
        self.usable
    }

    fn worktree_list(&self, _workspace: &Path) -> Vec<PathBuf> {
        self.calls.worktree_list.fetch_add(1, Ordering::SeqCst);
        self.worktrees.clone()
    }
}

#[cfg(test)]
#[path = "../tests/unit/git_tests.rs"]
mod tests;

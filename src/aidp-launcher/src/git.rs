use crate::git_error::GitError;
use crate::jobs::{run_streamed, Tx};
use crate::proc_util;
use std::process::Command;

/// Snapshot of the repository state.
#[derive(Clone, Default)]
pub struct GitInfo {
    pub branch: String,
    pub head: String,
    pub dirty: bool,
    pub ahead: u32,
    pub behind: u32,
    pub error: Option<String>,
}

/// A selectable branch.
#[derive(Clone, PartialEq)]
pub struct Branch {
    pub name: String,
    pub local: bool,
    /// Remote tracking it, `origin` when several do.
    pub remote: Option<String>,
}

const DEFAULT_REMOTE: &str = "origin";

fn git(root: &str) -> Command {
    let mut c = proc_util::command("git");
    c.arg("-C").arg(root);
    c
}

fn capture(root: &str, args: &[&str]) -> Result<String, GitError> {
    let out = git(root).args(args).output()?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(GitError::Failed(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ))
    }
}

/// Reads branch, HEAD, dirty flag and ahead/behind counters.
pub fn info(root: &str) -> GitInfo {
    let mut i = GitInfo::default();
    match capture(root, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        Ok(b) => i.branch = b,
        Err(e) => {
            i.error = Some(e.to_string());
            return i;
        }
    }
    i.head = capture(root, &["rev-parse", "--short", "HEAD"]).unwrap_or_default();
    i.dirty = capture(root, &["status", "--porcelain"]).is_ok_and(|s| !s.is_empty());
    if let Ok(s) = capture(
        root,
        &["rev-list", "--left-right", "--count", "HEAD...@{u}"],
    ) {
        let mut it = s.split_whitespace().map(|n| n.parse().unwrap_or(0));
        i.ahead = it.next().unwrap_or(0);
        i.behind = it.next().unwrap_or(0);
    }
    i
}

/// Full HEAD hash, empty on failure.
pub fn head(root: &str) -> String {
    capture(root, &["rev-parse", "HEAD"]).unwrap_or_default()
}

/// Lists local and remote branches, deduplicated.
pub fn branches(root: &str) -> Vec<Branch> {
    let remotes: Vec<String> = capture(root, &["remote"])
        .unwrap_or_default()
        .lines()
        .map(|s| s.trim().to_string())
        .collect();
    let raw = capture(root, &["branch", "-a", "--format=%(refname:short)"]).unwrap_or_default();
    parse_branches(&raw, &remotes)
}

fn parse_branches(raw: &str, remotes: &[String]) -> Vec<Branch> {
    let mut out: Vec<Branch> = Vec::new();
    for line in raw.lines().map(str::trim) {
        if line.is_empty()
            || line.starts_with('(')
            || line == "HEAD"
            || line.ends_with("/HEAD")
            || remotes.iter().any(|r| r == line)
        {
            continue;
        }
        let tracked = remotes.iter().find_map(|r| {
            let name = line.strip_prefix(&format!("{r}/"))?;
            Some((name, r.clone()))
        });
        let (name, local, remote) = match tracked {
            Some((name, remote)) => (name.to_string(), false, Some(remote)),
            None => (line.to_string(), true, None),
        };
        match out.iter_mut().find(|b| b.name == name) {
            Some(b) => {
                b.local |= local;
                let is_default = remote.as_deref() == Some(DEFAULT_REMOTE);
                if is_default || b.remote.is_none() {
                    b.remote = remote.or_else(|| b.remote.take());
                }
            }
            None => out.push(Branch {
                name,
                local,
                remote,
            }),
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Runs `git fetch --all --prune`.
pub fn fetch(root: &str, tx: &Tx) -> bool {
    run_streamed(git(root).args(["fetch", "--all", "--prune"]), "git", tx)
}

/// Runs `git pull --ff-only`.
pub fn pull(root: &str, tx: &Tx) -> bool {
    run_streamed(git(root).args(["pull", "--ff-only"]), "git", tx)
}

/// Checks out a branch, tracking the remote one when needed.
pub fn checkout(root: &str, b: &Branch, tx: &Tx) -> bool {
    run_streamed(git(root).args(checkout_args(b)), "git", tx)
}

fn checkout_args(b: &Branch) -> Vec<String> {
    match &b.remote {
        Some(remote) if !b.local => {
            let upstream = format!("{remote}/{}", b.name);
            vec!["checkout".into(), "-t".into(), upstream]
        }
        _ => vec!["checkout".into(), b.name.clone()],
    }
}

/// Paths changed between two commits.
pub fn changed(root: &str, old: &str, new: &str) -> Vec<String> {
    capture(root, &["diff", "--name-only", old, new])
        .unwrap_or_default()
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/git_tests.rs"]
mod tests;

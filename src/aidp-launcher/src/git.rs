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
}

fn git(root: &str) -> Command {
    let mut c = proc_util::command("git");
    c.arg("-C").arg(root);
    c
}

fn capture(root: &str, args: &[&str]) -> Result<String, String> {
    let out = git(root).args(args).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Reads branch, HEAD, dirty flag and ahead/behind counters.
pub fn info(root: &str) -> GitInfo {
    let mut i = GitInfo::default();
    match capture(root, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        Ok(b) => i.branch = b,
        Err(e) => {
            i.error = Some(e);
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
    let mut out: Vec<Branch> = Vec::new();
    for line in raw.lines().map(str::trim) {
        if line.is_empty()
            || line.starts_with('(')
            || line.contains("HEAD")
            || remotes.iter().any(|r| r == line)
        {
            continue;
        }
        let remote_name = remotes
            .iter()
            .find_map(|r| line.strip_prefix(&format!("{r}/")));
        let (name, local) = match remote_name {
            Some(n) => (n.to_string(), false),
            None => (line.to_string(), true),
        };
        match out.iter_mut().find(|b| b.name == name) {
            Some(b) => b.local |= local,
            None => out.push(Branch { name, local }),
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
    let mut c = git(root);
    if b.local {
        c.args(["checkout", &b.name]);
    } else {
        c.args(["checkout", "-t", &format!("origin/{}", b.name)]);
    }
    run_streamed(&mut c, "git", tx)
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

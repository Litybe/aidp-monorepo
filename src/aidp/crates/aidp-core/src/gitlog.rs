//! C7 (Lot 3, Capitalisation): git history as a differed signal for `reconcile`.
//!
//! `run::reconcile` marks a stage `completed` the moment its sub-agent's reply
//! envelope says so. That verdict is necessarily premature — nothing in the
//! reply envelope can know whether the commit it produced survives review, gets
//! hotfixed three hours later, or is reverted outright. This module supplies
//! that later verdict from the one source that actually has it: git history
//! itself.
//!
//! Two families of functions, deliberately split so the decision logic is
//! testable without a repository on disk:
//!   * **pure** — [`parse_log`] and [`verdicts`] are plain functions of data
//!     already in memory. No I/O, no `Path`, fully covered by fixture-driven
//!     unit tests (`tests/fixtures/gitlog/log-name-only.txt`).
//!   * **impure** — [`log`], [`head`], [`branch`] and [`changed`] delegate to
//!     [`crate::git::GitCli`]. `log`, `head` and `branch` degrade to empty/`None`; `changed`
//!     returns the git error, so the scope check and reconcile report the files as unverifiable.

use crate::tool_client::ToolError;
use aidp_util::paths::to_forward_slashes;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One commit as parsed from `git log`. `files` is the set of paths that
/// commit's tree changed relative to its first parent (`--name-only`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Commit {
    pub sha: String,
    pub subject: String,
    pub files: BTreeSet<String>,
    pub ts: String,
}

/// The later fate of a commit, as read back from history after the fact.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum Verdict {
    /// No later commit (within the lookback window) reverted it or looks like
    /// a fix targeting the same files.
    Success,
    /// A later commit within the window matches a fix/hotfix/patch keyword and
    /// shares at least `overlap` of its files (of the smaller of the two file
    /// sets — see [`verdicts`]).
    Hotfixed { by: String, overlap: f32 },
    /// A later commit's subject is exactly `Revert "<this commit's subject>"`.
    Reverted { by: String },
}

/// PURE: parse the raw output of
/// `git log --format=%H%x1f%s%x1f%aI --name-only`.
///
/// Robust to the exact blank-line placement `git` uses between entries (it can
/// vary by version and by whether a commit touched zero files): a line is
/// treated as a new commit header the moment it splits into exactly three
/// parts on the `\x1f` (0x1F, ASCII Unit Separator) field separator and the
/// first part looks like a hex object id; every other non-blank line is a file
/// path belonging to whichever commit header came before it. Blank lines are
/// pure separators and never produce empty entries in `Commit::files`.
pub fn parse_log(raw: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    let mut current: Option<Commit> = None;

    for raw_line in raw.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\u{1f}').collect();
        if parts.len() == 3 && looks_like_object_id(parts[0]) {
            if let Some(c) = current.take() {
                commits.push(c);
            }
            current = Some(Commit {
                sha: parts[0].to_string(),
                subject: parts[1].to_string(),
                files: BTreeSet::new(),
                ts: parts[2].to_string(),
            });
        } else if let Some(c) = current.as_mut() {
            c.files.insert(line.to_string());
        }
        // A stray file-looking line before any header is discarded: it cannot
        // belong to a commit we have not seen yet.
    }
    if let Some(c) = current.take() {
        commits.push(c);
    }
    commits
}

/// Whether `s` looks like a git object id (sha-1 or sha-256): non-empty and
/// entirely lowercase-or-digit hex. Guards [`parse_log`] against ever mistaking
/// a file path for a commit header on the (extremely unlikely) chance a path
/// segment itself contains a literal `\x1f`.
fn looks_like_object_id(s: &str) -> bool {
    !s.is_empty() && s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// `git log -n<n> [--since=<since>] --format=%H%x1f%s%x1f%aI --name-only`,
/// parsed via [`parse_log`]. Errors (git absent, `workspace` not a repository,
/// a malformed `since`) propagate to the caller — unlike [`head`]/[`changed`],
/// which are meant to be sprinkled through best-effort call sites, `log` is the
/// one function here a caller may legitimately want to know failed.
pub fn log(workspace: &Path, n: usize, since: Option<&str>) -> anyhow::Result<Vec<Commit>> {
    use crate::git::Git;
    crate::git::GitCli.log(workspace, n, since)
}

/// `git rev-parse HEAD`. `None` on any failure — the caller (`run::init`)
/// treats a `None` as "nothing to anchor", not as an error: a workspace with no
/// git repository must still be able to start a run.
pub fn head(workspace: &Path) -> Option<String> {
    use crate::git::Git;
    crate::git::GitCli.head(workspace)
}

/// `git rev-parse --abbrev-ref HEAD`, the source of `RunState::branch`.
/// `None` on any failure; a detached HEAD resolves to `"HEAD"`.
pub fn branch(workspace: &Path) -> Option<String> {
    use crate::git::Git;
    crate::git::GitCli.branch(workspace)
}

/// Every path this workspace has changed relative to `base`, combining
/// `git diff --name-only <base>` (committed changes) with
/// `git status --porcelain -z --untracked-files=all` (uncommitted changes, an untracked folder listed file by file, still sitting in the working
/// tree when `reconcile` runs). The second source already honors
/// `.gitignore`, so build artifacts never show up as noise. A rename
/// (`git status`'s `R  old -> new`) reports only the new path — the one that
/// actually exists for a scope check to classify. Deduplicated and sorted
/// (`BTreeSet`). An error, never an empty list, when either command fails.
pub fn changed(workspace: &Path, base: &str) -> Result<Vec<String>, ToolError> {
    use crate::git::Git;
    crate::git::GitCli.changed(workspace, base)
}

/// The body of [`changed`], parameterized over the `git` capture function
/// so [`crate::git::GitRunner`] owns the spawn and this module the parsing.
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
    for entry in crate::git::parse_porcelain_z(&status) {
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

fn fix_keyword_regex() -> &'static regex::Regex {
    static RE: once_cell::sync::OnceCell<regex::Regex> = once_cell::sync::OnceCell::new();
    RE.get_or_init(|| regex::Regex::new(r"(?i)\b(fix|hotfix|patch|revert|bugfix|fixup)\b").unwrap())
}

/// PURE: for every commit, its later fate within `window` subsequent commits
/// (by history order, i.e. commits that come *before* it in `commits` — `git
/// log` lists newest first, so index `j < i` is chronologically later than
/// index `i`).
///
/// Priority per commit, checked in order (mirrors the spec: revert beats
/// hotfix beats success — a commit that is both exactly reverted and later
/// patched is reported as reverted, the more decisive outcome):
///   1. [`Verdict::Reverted`] — some later commit's subject is exactly
///      `Revert "<this commit's subject>"`.
///   2. [`Verdict::Hotfixed`] — some later commit's subject matches
///      `\b(fix|hotfix|patch|revert|bugfix|fixup)\b` (case-insensitive) AND
///      shares at least `overlap` of its files, the fraction computed against
///      `min(|files_i|, |files_j|)` — the **smaller** of the two file sets —
///      so a small, tightly-targeted fix on top of a large multi-file change
///      still registers as a hotfix instead of being diluted by the big
///      commit's unrelated files.
///   3. [`Verdict::Success`] otherwise.
///
/// A commit with an empty file set can never be hotfixed (the overlap
/// denominator would be zero) — it can still be exactly reverted.
pub fn verdicts(commits: &[Commit], window: usize, overlap: f32) -> BTreeMap<String, Verdict> {
    let mut out = BTreeMap::new();
    let fix_re = fix_keyword_regex();

    for i in 0..commits.len() {
        let c = &commits[i];
        let start = i.saturating_sub(window);
        let mut verdict = Verdict::Success;

        // 1. Exact revert, nearest match first.
        let revert_subject = format!("Revert \"{}\"", c.subject);
        for later in commits[start..i].iter().rev() {
            if later.subject.trim() == revert_subject {
                verdict = Verdict::Reverted {
                    by: later.sha.clone(),
                };
                break;
            }
        }

        // 2. Hotfix, only when not already reverted.
        if matches!(verdict, Verdict::Success) {
            for later in commits[start..i].iter().rev() {
                if !fix_re.is_match(&later.subject) {
                    continue;
                }
                let denom = c.files.len().min(later.files.len());
                if denom == 0 {
                    continue;
                }
                let inter = c.files.intersection(&later.files).count();
                let ratio = inter as f32 / denom as f32;
                if ratio >= overlap {
                    verdict = Verdict::Hotfixed {
                        by: later.sha.clone(),
                        overlap: ratio,
                    };
                    break;
                }
            }
        }

        out.insert(c.sha.clone(), verdict);
    }

    out
}

#[cfg(test)]
#[path = "../tests/unit/gitlog_tests.rs"]
mod tests;

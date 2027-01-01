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
//!   * **impure** — [`crate::git::Git`] runs `git`; this module only parses what it prints.

use crate::models::git::Commit;
use std::collections::{BTreeMap, BTreeSet};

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

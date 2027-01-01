//! Lot 2a: git/gh session changes for `GET /api/sessions/:id/changes`.
//! A failing `git` or `gh` yields `None` or empty, so the route answers outside a repository too.

use crate::diff_parser::{is_binary_patch, is_binary_path, parse_unified_diff};
use crate::models::constants::process::{CAT_FILE, EXISTS_FLAG};
use crate::models::constants::session_git_ops::{
    AHEAD_BEHIND_ARGS, BASE_BRANCH_CANDIDATES, EMPTY_RANGE, HEAD_REF, LAST_RANGE, MERGE_BASE,
    PARENT_REF, REV_PARSE, SCOPE_BRANCH, SCOPE_LAST, VERIFY_FLAG,
};
use aidp_api_types::{DiffFile, DiffHunk, DiffLine, DiffLineKind, StructuredDiff};
use aidp_core::git::parse_porcelain_z;
use aidp_core::tool_client::ToolClient;
use aidp_unity::diff_alerts::unity_diff_alerts;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Component, Path};

/// One changed file as reported by `git status --porcelain` merged with
/// `git diff --numstat`.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFile {
    pub path: String,
    /// The two raw porcelain-v1 status characters, e.g. " M", "A ", "??", "R ".
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orig_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insertions: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deletions: Option<u32>,
}

fn normalize_path(p: &str) -> String {
    p.replace('\\', "/")
}

/// PURE: parse `git diff --numstat -z` output into `(path, insertions, deletions)`. A binary file
/// reads `-` and counts 0; a rename has an empty path column, then the old and the new path.
pub fn parse_numstat(raw: &str) -> Vec<(String, u32, u32)> {
    let mut out = Vec::new();
    let mut fields = raw.split('\0');
    while let Some(field) = fields.next() {
        let mut columns = field.splitn(3, '\t');
        let (Some(insertions), Some(deletions), Some(path)) =
            (columns.next(), columns.next(), columns.next())
        else {
            continue;
        };
        let path = if path.is_empty() {
            fields.nth(1).unwrap_or_default()
        } else {
            path
        };
        out.push((
            normalize_path(path),
            insertions.parse().unwrap_or(0),
            deletions.parse().unwrap_or(0),
        ));
    }
    out
}

/// PURE: join `status` (source of truth for which files appear — it alone
/// sees untracked files) with `stat` (fills in `insertions`/`deletions` when
/// available). A file present only in `stat` (committed since the base sha
/// but clean in the worktree) still appears, with status `"  "` (two
/// spaces), letting the caller tell it apart from a worktree change.
pub fn merge(status: Vec<ChangedFile>, stat: Vec<(String, u32, u32)>) -> Vec<ChangedFile> {
    let mut out: Vec<ChangedFile> = status;

    for (path, ins, del) in stat {
        if let Some(existing) = out.iter_mut().find(|f| f.path == path) {
            existing.insertions = Some(ins);
            existing.deletions = Some(del);
        } else {
            out.push(ChangedFile {
                path,
                status: "  ".to_string(),
                orig_path: None,
                insertions: Some(ins),
                deletions: Some(del),
            });
        }
    }

    out
}

/// Run `git <args>` in `cwd`, returning trimmed (trailing only) stdout on
/// success. `None` on any failure (git absent, non-zero exit, not a
/// repository, empty output) — every impure function in this module is built
/// from this primitive and inherits its non-failure contract.
fn run_git(cwd: &Path, args: &[&str]) -> Option<String> {
    ToolClient::git(&*aidp_core::host_runner::current(), cwd).optional(args)
}

/// `git rev-parse HEAD`, i.e. `startSha`.
pub fn head(cwd: &Path) -> Option<String> {
    run_git(cwd, &["rev-parse", "HEAD"])
}

/// `git rev-parse --abbrev-ref HEAD`.
pub fn current_branch(cwd: &Path) -> Option<String> {
    run_git(cwd, &["rev-parse", "--abbrev-ref", "HEAD"])
}

/// PURE: whether `git_dir` is a linked worktree's git dir, i.e. differs from the shared `common_dir`.
pub fn is_linked_worktree(git_dir: &str, common_dir: &str) -> bool {
    let normal = |path: &str| path.replace('\\', "/").trim_end_matches('/').to_lowercase();
    normal(git_dir) != normal(common_dir)
}

/// `(is_worktree, worktree_root)` of `cwd` from one `git rev-parse`; `(false, None)` outside a repository.
pub fn worktree_info(cwd: &Path) -> (bool, Option<String>) {
    let Some(raw) = run_git(
        cwd,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
            "--show-toplevel",
        ],
    ) else {
        return (false, None);
    };
    let mut lines = raw.lines();
    match (lines.next(), lines.next(), lines.next()) {
        (Some(git_dir), Some(common_dir), root) => (
            is_linked_worktree(git_dir, common_dir),
            root.map(str::to_string),
        ),
        _ => (false, None),
    }
}

/// The worktree changes, untracked folders listed file by file. Empty (never an error) when the
/// command fails, e.g. `cwd` is not a git repository.
pub fn status(cwd: &Path) -> Vec<ChangedFile> {
    let args = ["status", "--porcelain", "-z", "--untracked-files=all"];
    let Some(raw) = run_git(cwd, &args) else {
        return Vec::new();
    };
    parse_porcelain_z(&raw)
        .into_iter()
        .map(|entry| ChangedFile {
            path: normalize_path(&entry.path),
            status: entry.code,
            orig_path: entry.orig_path.as_deref().map(normalize_path),
            insertions: None,
            deletions: None,
        })
        .collect()
}

/// `git diff --numstat <base>`. Returns `None` (distinct from `Some(vec![])`) when `base` cannot
/// be resolved: that distinction lets the route report a stale `startSha` instead of an empty diff.
pub fn diff_stat(cwd: &Path, base: &str) -> Option<Vec<(String, u32, u32)>> {
    diff_stat_with(&*aidp_core::host_runner::current(), cwd, base)
}

fn diff_stat_with(
    runner: &dyn aidp_core::process_runner::ProcessRunner,
    cwd: &Path,
    base: &str,
) -> Option<Vec<(String, u32, u32)>> {
    ToolClient::git(runner, cwd)
        .raw(&["diff", "--numstat", "-z", base])
        .ok()
        .map(|raw| parse_numstat(&raw))
}

/// PURE: parse `git diff --name-status -z` into `path -> (status letter, origin of a rename)`.
fn parse_name_status(raw: &str) -> HashMap<String, (String, Option<String>)> {
    let mut out = HashMap::new();
    let mut fields = raw.split('\0');
    while let Some(code) = fields.next() {
        let Some(letter) = code.chars().next() else {
            continue;
        };
        let orig = matches!(letter, 'R' | 'C')
            .then(|| fields.next().map(normalize_path))
            .flatten();
        let Some(path) = fields.next() else { break };
        out.insert(normalize_path(path), (letter.to_string(), orig));
    }
    out
}

/// True for a relative path with no `..` component; `[...slug].tsx` is a plain file name.
fn stays_inside(file: &str) -> bool {
    !file.is_empty()
        && !file.contains('\0')
        && Path::new(file)
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

/// `git diff <base> -- <file>`, for the caller-supplied `?file=` value. The
/// path is passed after a literal `--` separator so a value starting with
/// `-` can never be read as a flag. Values with a `..` component, a NUL byte, or
/// that are absolute are rejected (`None`) without ever reaching git — git
/// already confines a relative path to the repository, so no canonicalize is
/// attempted here.
pub fn file_diff(cwd: &Path, base: &str, file: &str) -> Option<String> {
    if !stays_inside(file) {
        return None;
    }
    run_git(cwd, &["diff", base, "--", file])
}

/// The patch of one file of the structured diff; a rename needs both paths to be detected.
fn renamed_patch(cwd: &Path, base: &str, orig: Option<&str>, file: &str) -> Option<String> {
    match orig {
        Some(orig) if stays_inside(orig) && stays_inside(file) => {
            run_git(cwd, &["diff", "-M", base, "--", orig, file])
        }
        _ => file_diff(cwd, base, file),
    }
}

/// The patches of one `git diff <base>` run, keyed by their `diff --git` line.
fn patches_by_header(cwd: &Path, base: &str) -> HashMap<String, String> {
    let args = ["diff", "-M", "--src-prefix=a/", "--dst-prefix=b/", base];
    let raw = run_git(cwd, &args).unwrap_or_default();
    let mut patches: HashMap<String, String> = HashMap::new();
    let mut header = None;
    for line in raw.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            header = Some(line.trim_end());
        }
        if let Some(header) = header {
            patches
                .entry(header.to_string())
                .or_default()
                .push_str(line);
        }
    }
    patches
}

/// `git cat-file -e <sha>^{commit}`: whether `sha` resolves to a commit in
/// this repository.
pub fn sha_exists(cwd: &Path, sha: &str) -> bool {
    let arg = format!("{sha}^{{commit}}");
    ToolClient::git(&*aidp_core::host_runner::current(), cwd).succeeds(&[
        CAT_FILE,
        EXISTS_FLAG,
        &arg,
    ])
}

/// `status(cwd).len()`, for the bus event.
pub fn changed_count(cwd: &Path) -> usize {
    status(cwd).len()
}

/// The `--json` field list shared by `pr()` and `pr_for_branch()`.
const PR_JSON_FIELDS: &str = "number,title,state,url,isDraft,headRefOid,statusCheckRollup";
const MERGED_PRS_LIMIT: &str = "100";
const MERGED_PRS_FIELDS: &str = "headRefName,headRefOid";

/// PURE: the `gh pr view [<branch>] --json <fields>` argument vector.
/// Extracted out of `pr_view` so the branch-selection logic (checked-out PR
/// vs. a named branch's PR) is unit-testable without shelling out to `gh`.
fn pr_view_args(branch: Option<&str>) -> Vec<&str> {
    let mut args = vec!["pr", "view"];
    if let Some(b) = branch {
        args.push(b);
    }
    args.push("--json");
    args.push(PR_JSON_FIELDS);
    args
}

/// Shared impure body of `pr()` and `pr_for_branch()`: run
/// `gh pr view [<branch>] --json <fields>` in `cwd`, shelled out locally
/// with `.current_dir(cwd)` (unlike `aidp-integrations::gh::gh()`, which
/// never sets a working directory and would answer for whichever repo the
/// daemon itself happens to be in). Returns `None` when `gh` is missing,
/// unauthenticated, or the target branch has no PR (`gh` exiting non-zero is
/// the normal no-PR case, not an error to surface). The raw
/// `statusCheckRollup` is kept as-is; the caller is responsible for
/// summarizing it.
///
/// This function shells out to a network-backed CLI and must NEVER be called
/// on a per-request or per-tick path — only on a session-ended event or on
/// the periodic merge probe.
fn pr_view(cwd: &Path, branch: Option<&str>) -> Option<Value> {
    let reply = ToolClient::gh(&*aidp_core::host_runner::current())
        .within(cwd)
        .bytes(&pr_view_args(branch))
        .ok()?;
    serde_json::from_slice(&reply).ok()
}

/// PR of the checked-out branch in `cwd`; network-backed, so never per request
/// except through the `prs.rs` TTL cache. See `pr_view` for the failure posture.
pub fn pr(cwd: &Path) -> Option<Value> {
    pr_view(cwd, None)
}

/// Like `pr()`, but asks about `branch` instead of whatever is checked out —
/// `gh pr view <branch> --json …` run in `cwd`, without checking `branch`
/// out. Same `None`-on-failure posture as `pr()`. See `pr_view` for the cost
/// warning: this shells out to a network-backed CLI and must NEVER be called
/// on a per-request or per-tick path — only on a session-ended event or on
/// the periodic merge probe.
pub fn pr_for_branch(cwd: &Path, branch: &str) -> Option<Value> {
    pr_view(cwd, Some(branch))
}

/// Head OID of `branch`'s PR when GitHub reports it as `MERGED`.
pub fn merged_pr_oid(cwd: &Path, branch: &str) -> Option<String> {
    let view = pr_for_branch(cwd, branch)?;
    (view.get("state").and_then(Value::as_str) == Some("MERGED"))
        .then(|| {
            view.get("headRefOid")
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .flatten()
}

/// Merged PR head `(branch, oid)` pairs from GitHub; returns empty when `gh` is unavailable.
pub fn merged_prs(cwd: &Path) -> Vec<(String, String)> {
    let reply = match ToolClient::gh(&*aidp_core::host_runner::current())
        .within(cwd)
        .bytes(&[
            "pr",
            "list",
            "--state",
            "merged",
            "--limit",
            MERGED_PRS_LIMIT,
            "--json",
            MERGED_PRS_FIELDS,
        ]) {
        Ok(bytes) => bytes,
        Err(error) => {
            tracing::warn!(cwd = %cwd.display(), %error, "cannot list merged PRs");
            return Vec::new();
        }
    };
    let rows = match serde_json::from_slice::<Vec<Value>>(&reply) {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(cwd = %cwd.display(), %error, "cannot parse merged PRs response");
            return Vec::new();
        }
    };
    rows.into_iter()
        .filter_map(|row| {
            Some((
                row.get("headRefName")?.as_str()?.to_string(),
                row.get("headRefOid")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

/// Assemble the `GET /sessions/:id/changes` JSON body (the non-`?file=`
/// branch): resolves `baseShaMissing` from a single `diff_stat` call (no
/// separate `sha_exists` round trip — `diff_stat` already returns `None`
/// when `base` doesn't resolve, per its own doc comment), merges worktree
/// status with the diff stat, sums insertions/deletions, and optionally
/// attaches the current PR. `baseShaMissing` is only ever `true` when
/// `start_sha` is `Some` and it failed to resolve — a session that never had
/// a `start_sha` simply omits the key, since there is nothing to diff
/// against and that is not itself a missing/stale base.
pub fn build_response(
    cwd: &Path,
    session_id: &str,
    cwd_str: &str,
    start_sha: Option<&str>,
    want_pr: bool,
) -> Value {
    let files_status = status(cwd);
    let stat = start_sha.and_then(|sha| diff_stat(cwd, sha));
    let base_sha_missing = start_sha.is_some() && stat.is_none();
    let files = match stat {
        Some(s) => merge(files_status, s),
        None => files_status,
    };
    let insertions: u32 = files.iter().filter_map(|f| f.insertions).sum();
    let deletions: u32 = files.iter().filter_map(|f| f.deletions).sum();

    let mut obj = serde_json::Map::new();
    obj.insert(
        "sessionId".to_string(),
        Value::String(session_id.to_string()),
    );
    obj.insert("cwd".to_string(), Value::String(cwd_str.to_string()));
    if let Some(sha) = start_sha {
        obj.insert("startSha".to_string(), Value::String(sha.to_string()));
    }
    if base_sha_missing {
        obj.insert("baseShaMissing".to_string(), Value::Bool(true));
    }
    if let Some(branch) = current_branch(cwd) {
        obj.insert("branch".to_string(), Value::String(branch));
    }
    obj.insert("files".to_string(), serde_json::to_value(files).unwrap());
    obj.insert("insertions".to_string(), Value::from(insertions));
    obj.insert("deletions".to_string(), Value::from(deletions));

    if want_pr {
        if let Some(pr_value) = pr(cwd) {
            obj.insert("pr".to_string(), pr_value);
        }
    }

    Value::Object(obj)
}

/// Short SHA and subject of HEAD commit in `cwd`, if available.
pub fn latest_commit(cwd: &Path) -> Option<(String, String)> {
    let raw = run_git(cwd, &["log", "-1", "--format=%h%n%s"])?;
    let mut lines = raw.lines();
    let sha = lines.next()?.trim().to_string();
    let msg = lines.next().unwrap_or("").trim().to_string();
    if sha.is_empty() {
        None
    } else {
        Some((sha, msg))
    }
}

/// A file whose patch or content is larger is flagged `tooLarge` and carries no hunk.
const MAX_FILE_DIFF_BYTES: usize = 256 * 1024;
/// Files of one structured diff; the rest is announced by `hasMore`.
const MAX_DIFF_FILES: usize = 300;

/// The content of one file as the structured diff shows it.
#[derive(Default)]
struct FileBody {
    binary: bool,
    too_large: bool,
    hunks: Vec<DiffHunk>,
    added_lines: u32,
}

fn line_count(mut file: std::fs::File, head: &[u8]) -> u32 {
    let newlines = |bytes: &[u8]| bytes.iter().filter(|byte| **byte == b'\n').count();
    let mut count = newlines(head);
    let mut last = head.last().copied();
    let mut chunk = [0u8; 8192];
    while let Ok(read @ 1..) = file.read(&mut chunk) {
        count += newlines(&chunk[..read]);
        last = Some(chunk[read - 1]);
    }
    count += usize::from(last.is_some_and(|byte| byte != b'\n'));
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn untracked_diff(cwd: &Path, file: &str) -> FileBody {
    if !stays_inside(file) {
        return FileBody::default();
    }
    let Ok(mut f) = std::fs::File::open(cwd.join(file)) else {
        return FileBody::default();
    };
    let mut buf = Vec::new();
    if (&mut f)
        .take((MAX_FILE_DIFF_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .is_err()
    {
        return FileBody::default();
    }
    if buf.contains(&0) {
        return FileBody {
            binary: true,
            ..FileBody::default()
        };
    }
    if buf.len() > MAX_FILE_DIFF_BYTES {
        return FileBody {
            too_large: true,
            added_lines: line_count(f, &buf),
            ..FileBody::default()
        };
    }
    let text = String::from_utf8_lossy(&buf);
    let lines: Vec<DiffLine> = text
        .lines()
        .enumerate()
        .map(|(i, line)| DiffLine {
            kind: DiffLineKind::Add,
            old_line: None,
            new_line: Some((i + 1) as u32),
            text: line.to_string(),
        })
        .collect();
    let count = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    if count == 0 {
        return FileBody::default();
    }
    let hunk = DiffHunk {
        header: format!("@@ -0,0 +1,{count} @@"),
        old_start: 0,
        old_count: 0,
        new_start: 1,
        new_count: count,
        lines,
    };
    FileBody {
        hunks: vec![hunk],
        added_lines: count,
        ..FileBody::default()
    }
}

fn tracked_body(patch: Option<&str>) -> FileBody {
    let Some(patch) = patch else {
        return FileBody::default();
    };
    if is_binary_patch(patch) {
        FileBody {
            binary: true,
            ..FileBody::default()
        }
    } else if patch.len() > MAX_FILE_DIFF_BYTES {
        FileBody {
            too_large: true,
            ..FileBody::default()
        }
    } else {
        FileBody {
            hunks: parse_unified_diff(patch),
            ..FileBody::default()
        }
    }
}

/// Builds a [`StructuredDiff`] from the session worktree against `start_sha` (or `HEAD`).
pub fn build_structured_diff(cwd: &Path, start_sha: Option<&str>) -> StructuredDiff {
    build_diff_against(cwd, start_sha.unwrap_or("HEAD"), status(cwd))
}

/// `(behind, ahead)` of `HEAD` against its upstream; `None` without an upstream.
pub fn ahead_behind(cwd: &Path) -> Option<(u32, u32)> {
    run_git(cwd, &AHEAD_BEHIND_ARGS).and_then(|raw| parse_ahead_behind(&raw))
}

/// PURE: parses `git rev-list --left-right --count` output `<behind>\t<ahead>` into `(behind, ahead)`.
pub fn parse_ahead_behind(output: &str) -> Option<(u32, u32)> {
    let mut parts = output.split_whitespace();
    let behind = parts.next()?.parse().ok()?;
    let ahead = parts.next()?.parse().ok()?;
    match parts.next() {
        None => Some((behind, ahead)),
        Some(_) => None,
    }
}

/// Merge base of `HEAD` and the first existing base branch, else `fallback`.
fn merge_base_ref(cwd: &Path, fallback: &str) -> String {
    BASE_BRANCH_CANDIDATES
        .iter()
        .find_map(|candidate| run_git(cwd, &[MERGE_BASE, HEAD_REF, candidate]))
        .unwrap_or_else(|| fallback.to_string())
}

/// Structured diff for `scope`: `branch` (since the base branch), `last` (`HEAD~1..HEAD`), else uncommitted.
pub fn build_scoped_diff(cwd: &Path, start_sha: Option<&str>, scope: &str) -> StructuredDiff {
    let fallback = start_sha.unwrap_or(HEAD_REF);
    match scope {
        SCOPE_BRANCH => build_diff_against(cwd, &merge_base_ref(cwd, fallback), status(cwd)),
        SCOPE_LAST => {
            let range = if run_git(cwd, &[REV_PARSE, VERIFY_FLAG, PARENT_REF]).is_some() {
                LAST_RANGE
            } else {
                EMPTY_RANGE
            };
            build_diff_against(cwd, range, Vec::new())
        }
        _ => build_structured_diff(cwd, start_sha),
    }
}

fn build_diff_against(cwd: &Path, base: &str, files_status: Vec<ChangedFile>) -> StructuredDiff {
    let stat = diff_stat(cwd, base);
    let mut merged = match stat {
        Some(s) => merge(files_status, s),
        None => files_status,
    };
    let names = run_git(cwd, &["diff", "--name-status", "-z", "-M", base])
        .map(|raw| parse_name_status(&raw))
        .unwrap_or_default();
    for file in merged
        .iter_mut()
        .filter(|file| file.status.trim().is_empty())
    {
        if let Some((status, orig_path)) = names.get(&file.path) {
            file.status.clone_from(status);
            file.orig_path.clone_from(orig_path);
        }
    }
    let has_more = merged.len() > MAX_DIFF_FILES;
    let patches = patches_by_header(cwd, base);
    let mut insertions: u32 = merged.iter().filter_map(|file| file.insertions).sum();
    let deletions: u32 = merged.iter().filter_map(|file| file.deletions).sum();
    let files: Vec<DiffFile> = merged
        .into_iter()
        .take(MAX_DIFF_FILES)
        .map(|file| {
            let trimmed_status = file.status.trim().to_string();
            let body = if is_binary_path(&file.path) {
                FileBody {
                    binary: true,
                    ..FileBody::default()
                }
            } else if trimmed_status == "??" {
                untracked_diff(cwd, &file.path)
            } else {
                let found = [file.orig_path.as_deref(), Some(file.path.as_str())]
                    .into_iter()
                    .flatten()
                    .find_map(|old| patches.get(&format!("diff --git a/{old} b/{}", file.path)));
                match found {
                    Some(patch) => tracked_body(Some(patch)),
                    None => tracked_body(
                        renamed_patch(cwd, base, file.orig_path.as_deref(), &file.path).as_deref(),
                    ),
                }
            };
            let add = file.insertions.unwrap_or(body.added_lines);
            if file.insertions.is_none() {
                insertions = insertions.saturating_add(add);
            }
            DiffFile {
                path: file.path,
                previous_path: file.orig_path,
                status: trimmed_status,
                additions: add,
                deletions: file.deletions.unwrap_or(0),
                viewed: false,
                binary: body.binary,
                too_large: body.too_large,
                hunks: body.hunks,
            }
        })
        .collect();
    let (commit_sha, commit_message) = latest_commit(cwd)
        .map(|(s, m)| (Some(s), Some(m)))
        .unwrap_or((None, None));
    let alerts = unity_diff_alerts(&files, !has_more);
    StructuredDiff {
        title: None,
        branch: current_branch(cwd),
        base_branch: None,
        repo: None,
        number: None,
        head_sha: head(cwd),
        state: None,
        commit_sha,
        commit_message,
        insertions,
        deletions,
        has_more,
        files,
        alerts,
    }
}

#[cfg(test)]
#[path = "../tests/unit/changes_tests.rs"]
mod stat_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linked_worktree_is_a_git_dir_apart_from_the_common_one() {
        assert!(!is_linked_worktree("C:/r/.git", "C:\\r\\.git"));
        assert!(is_linked_worktree("C:/r/.git/worktrees/w", "C:/r/.git"));
    }

    use aidp_core::host_runner::{install, RunnerGuard};
    use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
    use aidp_testkit::{FakeGit, TempWorkspace};
    use std::process::Output;
    use std::sync::Arc;

    /// A repository on `main` holding `files`, answered from memory for as long as the guard lives.
    fn tmp_repo(label: &str, files: &[(&str, &str)]) -> (TempWorkspace, RunnerGuard) {
        let (workspace, git) = tmp_repo_with_git(label, files);
        (workspace, install(git))
    }

    fn tmp_repo_with_git(label: &str, files: &[(&str, &str)]) -> (TempWorkspace, Arc<FakeGit>) {
        let workspace = TempWorkspace::new(&format!("changes-{label}"));
        let git = Arc::new(FakeGit::new());
        git.seed(workspace.path(), None, "main", files);
        (workspace, git)
    }

    /// A git that reports one committed rename with a one-line change.
    struct RenameRunner {
        patch: &'static str,
    }

    impl ProcessRunner for RenameRunner {
        fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
            let line = spec.args.join(" ");
            let stdout = if line.contains("--numstat") {
                "1\t1\t\0old.rs\0new.rs\0"
            } else if line.contains("--name-status") {
                "R050\0old.rs\0new.rs\0"
            } else if line.contains("--src-prefix") {
                self.patch
            } else {
                ""
            };
            Ok(Output {
                status: std::process::ExitStatus::default(),
                stdout: stdout.as_bytes().to_vec(),
                stderr: Vec::new(),
            })
        }

        fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
            Err(std::io::ErrorKind::Unsupported.into())
        }
    }

    // --- pure: parse_numstat ----------------------------------------------

    #[test]
    fn numstat_reads_full_paths_exact_counts_binaries_and_renames() {
        let raw = "500\t3\tsrc/a/very/long/été.rs\0-\t-\timg.png\x000\t0\t\0old.rs\0new.rs\0";
        assert_eq!(
            parse_numstat(raw),
            [
                ("src/a/very/long/été.rs".to_string(), 500, 3),
                ("img.png".to_string(), 0, 0),
                ("new.rs".to_string(), 0, 0),
            ]
        );
    }

    #[test]
    fn a_new_folder_is_listed_with_its_files() {
        let (workspace, _git) = tmp_repo("new-folder", &[("tracked.rs", "one\n")]);
        std::fs::create_dir_all(workspace.path().join("new")).unwrap();
        std::fs::write(workspace.path().join("new/a.rs"), "a\n").unwrap();
        let paths: Vec<String> = status(workspace.path())
            .into_iter()
            .map(|f| f.path)
            .collect();
        assert_eq!(paths, ["new/a.rs"]);
    }

    // --- pure: merge --------------------------------------------------------

    #[test]
    fn merge_fills_stats_keeps_untracked_and_surfaces_stat_only() {
        let status = vec![
            ChangedFile {
                path: "a.rs".to_string(),
                status: " M".to_string(),
                orig_path: None,
                insertions: None,
                deletions: None,
            },
            ChangedFile {
                path: "untracked.rs".to_string(),
                status: "??".to_string(),
                orig_path: None,
                insertions: None,
                deletions: None,
            },
        ];
        let stat = vec![
            ("a.rs".to_string(), 3, 1),
            ("committed_clean.rs".to_string(), 5, 2),
        ];
        let merged = merge(status, stat);
        assert_eq!(merged.len(), 3);
        let a = merged.iter().find(|f| f.path == "a.rs").unwrap();
        assert_eq!(a.insertions, Some(3));
        assert_eq!(a.deletions, Some(1));
        let untracked = merged.iter().find(|f| f.path == "untracked.rs").unwrap();
        assert_eq!(untracked.status, "??");
        assert!(untracked.insertions.is_none());
        let committed = merged
            .iter()
            .find(|f| f.path == "committed_clean.rs")
            .unwrap();
        assert_eq!(committed.status, "  ");
        assert_eq!(committed.insertions, Some(5));
        assert_eq!(committed.deletions, Some(2));
    }

    // --- pure: pr_view_args ---------------------------------------------------

    #[test]
    fn pr_view_args_targets_the_named_branch_without_checking_it_out() {
        assert_eq!(
            pr_view_args(None),
            vec!["pr", "view", "--json", PR_JSON_FIELDS]
        );
        assert_eq!(
            pr_view_args(Some("feat/lot-9a")),
            vec!["pr", "view", "feat/lot-9a", "--json", PR_JSON_FIELDS]
        );
    }

    // --- serde round-trip ----------------------------------------------------

    #[test]
    fn changed_file_serde_round_trip_is_camel_case_and_omits_none() {
        let f = ChangedFile {
            path: "a.rs".to_string(),
            status: " M".to_string(),
            orig_path: None,
            insertions: Some(3),
            deletions: None,
        };
        let json = serde_json::to_value(&f).unwrap();
        assert_eq!(json["path"], "a.rs");
        assert_eq!(json["status"], " M");
        assert!(json.get("origPath").is_none());
        assert_eq!(json["insertions"], 3);
        assert!(json.get("deletions").is_none());

        let back: ChangedFile = serde_json::from_value(json).unwrap();
        assert_eq!(back.path, "a.rs");
        assert_eq!(back.insertions, Some(3));
        assert!(back.deletions.is_none());
    }

    // --- impure: against an in-memory repository ------------------------------

    #[test]
    fn it_impure_functions_round_trip_on_a_repository_and_degrade_outside_one() {
        let (_ws, _git) = tmp_repo("roundtrip", &[("tracked.rs", "one\n")]);
        let dir = _ws.path();

        let sha = head(dir).expect("HEAD must resolve on a repo with a commit");
        assert_eq!(sha.len(), 40);
        assert!(current_branch(dir).is_some());
        assert!(sha_exists(dir, &sha));
        assert!(!sha_exists(dir, "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef"));

        // Modify the tracked file and add an untracked one.
        std::fs::write(dir.join("tracked.rs"), "one\ntwo\n").unwrap();
        std::fs::write(dir.join("untracked.rs"), "new\n").unwrap();

        let files = status(dir);
        assert!(files
            .iter()
            .any(|f| f.path == "tracked.rs" && f.status == " M"));
        assert!(files
            .iter()
            .any(|f| f.path == "untracked.rs" && f.status == "??"));
        assert_eq!(changed_count(dir), files.len());

        // diff_stat against the real base sha succeeds; against a fabricated
        // sha it degrades to None.
        assert!(diff_stat(dir, &sha).is_some());
        assert!(diff_stat(dir, "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef").is_none());

        // Outside a git repository entirely, everything degrades.
        let _norepo = TempWorkspace::new("changes-norepo");
        let norepo = _norepo.path();
        assert!(head(norepo).is_none());
        assert!(current_branch(norepo).is_none());
        assert!(status(norepo).is_empty());
        assert!(diff_stat(norepo, "HEAD").is_none());
        assert_eq!(changed_count(norepo), 0);
        assert!(!sha_exists(norepo, "HEAD"));
    }

    // --- build_response ------------------------------------------------------

    #[test]
    fn it_build_response_omits_base_sha_missing_when_no_start_sha() {
        let (_ws, _git) = tmp_repo("build-response-no-start-sha", &[]);
        let dir = _ws.path();
        let value = build_response(dir, "sess-1", &dir.display().to_string(), None, false);
        assert!(value.get("baseShaMissing").is_none());
        assert!(value.get("startSha").is_none());
    }

    #[test]
    fn it_build_response_sets_base_sha_missing_when_start_sha_does_not_resolve() {
        let (_ws, _git) = tmp_repo("build-response-stale-sha", &[("tracked.rs", "one\n")]);
        let dir = _ws.path();
        let stale = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeef";
        let value = build_response(
            dir,
            "sess-2",
            &dir.display().to_string(),
            Some(stale),
            false,
        );
        assert_eq!(value["baseShaMissing"], true);
        assert_eq!(value["startSha"], stale);
    }

    #[test]
    fn it_build_response_merges_diff_and_sums_insertions_deletions_for_a_resolved_sha() {
        let (_ws, _git) = tmp_repo("build-response-resolved-sha", &[("tracked.rs", "one\n")]);
        let dir = _ws.path();
        let sha = head(dir).unwrap();

        std::fs::write(dir.join("tracked.rs"), "one\ntwo\nthree\n").unwrap();
        std::fs::write(dir.join("untracked.rs"), "new\n").unwrap();

        let value = build_response(dir, "sess-3", &dir.display().to_string(), Some(&sha), false);
        assert!(value.get("baseShaMissing").is_none());
        assert_eq!(value["startSha"], sha);
        let files = value["files"].as_array().unwrap();
        assert!(files.iter().any(|f| f["path"] == "tracked.rs"));
        assert!(files.iter().any(|f| f["path"] == "untracked.rs"));
        assert!(value["insertions"].as_u64().unwrap() >= 2);
    }

    #[test]
    fn it_file_diff_rejects_dangerous_values() {
        let (_ws, _git) = tmp_repo("filediff-reject", &[]);
        let dir = _ws.path();
        assert!(file_diff(dir, "HEAD", "../escape.rs").is_none());
        assert!(file_diff(dir, "HEAD", "/abs/path.rs").is_none());
        assert!(file_diff(dir, "HEAD", "with\0nul").is_none());
        assert!(file_diff(dir, "HEAD", "").is_none());
    }

    #[test]
    fn a_name_with_three_dots_keeps_its_diff() {
        let (workspace, _git) = tmp_repo("dots", &[("tracked.rs", "one\n")]);
        let dir = workspace.path();
        std::fs::write(dir.join("[...slug].tsx"), "page\n").unwrap();
        let diff = build_structured_diff(dir, None);
        assert_eq!(diff.files[0].path, "[...slug].tsx");
        assert_eq!(diff.files[0].hunks[0].lines[0].text, "page");
    }

    #[test]
    fn a_committed_file_has_a_status() {
        let (workspace, git) = tmp_repo_with_git("committed", &[("tracked.rs", "one\n")]);
        let _installed = install(git.clone());
        let dir = workspace.path();
        let base = head(dir).unwrap();
        std::fs::write(dir.join("added.rs"), "new\n").unwrap();
        git.run(dir, &["add", "added.rs"]).unwrap();
        git.run(dir, &["commit", "-m", "add"]).unwrap();
        let diff = build_structured_diff(dir, Some(&base));
        assert_eq!(diff.files.len(), 1);
        assert_eq!(diff.files[0].status, "A");
    }

    #[test]
    fn a_committed_rename_shows_its_change_only() {
        let patch = "diff --git a/old.rs b/new.rs\nrename from old.rs\nrename to new.rs\n\
                     --- a/old.rs\n+++ b/new.rs\n@@ -1 +1 @@\n-a\n+b\n";
        let _runner = install(Arc::new(RenameRunner { patch }));
        let diff = build_structured_diff(Path::new("."), Some("base"));
        assert_eq!(diff.files[0].status, "R");
        assert_eq!(diff.files[0].previous_path.as_deref(), Some("old.rs"));
        assert_eq!(diff.files[0].hunks[0].lines.len(), 2);
    }

    #[test]
    fn an_oversized_diff_is_cut_and_says_so() {
        let (workspace, _git) = tmp_repo("limits", &[("tracked.rs", "one\n")]);
        let dir = workspace.path();
        let big = "x\n".repeat(MAX_FILE_DIFF_BYTES);
        std::fs::write(dir.join("000-big.rs"), &big).unwrap();
        for index in 0..MAX_DIFF_FILES {
            std::fs::write(dir.join(format!("f{index:03}.rs")), "a\n").unwrap();
        }
        let diff = build_structured_diff(dir, None);
        assert!(diff.has_more);
        assert_eq!(diff.files.len(), MAX_DIFF_FILES);
        assert!(diff.files[0].too_large);
        assert!(diff.files[0].hunks.is_empty());
        assert_eq!(diff.files[0].additions as usize, MAX_FILE_DIFF_BYTES);
    }

    #[test]
    fn it_build_structured_diff_parses_hunks_from_repo() {
        let (_ws, _git) = tmp_repo("structured-diff", &[("a.rs", "let a = 1;\n")]);
        let dir = _ws.path();
        let sha = head(dir).unwrap();
        std::fs::write(dir.join("a.rs"), "let a = 2;\nlet b = 3;\n").unwrap();
        let diff = build_structured_diff(dir, Some(&sha));
        assert_eq!(diff.files.len(), 1);
        assert_eq!(diff.files[0].path, "a.rs");
        assert!(!diff.files[0].hunks.is_empty());
        assert!(diff.commit_sha.is_some());
    }
}

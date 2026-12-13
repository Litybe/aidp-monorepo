//! Git worktree checkpoints (`refs/aidp/checkpoints/<session>/<turn>`) and explicit rewind.

use crate::models::constants::process::GIT_PROGRAM;
use crate::models::constants::session_checkpoints::{
    BLOCKED_LIVE_SESSION, BLOCKED_MAIN_WORKTREE, BLOCKED_NOT_GIT, REF_PREFIX,
};
use aidp_api_types::SessionCheckpoint;
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner, ProcessSpec};
use anyhow::{anyhow, bail, Context};
use std::path::{Path, PathBuf};

const MAX_LABEL_CHARS: usize = 60;
const ENV_GIT_INDEX_FILE: &str = "GIT_INDEX_FILE";
const ENV_GIT_AUTHOR_NAME: &str = "GIT_AUTHOR_NAME";
const ENV_GIT_AUTHOR_EMAIL: &str = "GIT_AUTHOR_EMAIL";
const ENV_GIT_COMMITTER_NAME: &str = "GIT_COMMITTER_NAME";
const ENV_GIT_COMMITTER_EMAIL: &str = "GIT_COMMITTER_EMAIL";
const CHECKPOINT_AUTHOR: &str = "aidp";
const CHECKPOINT_EMAIL: &str = "aidp@local";

/// Pure: private git ref storing the snapshot of `session_id` before `turn`.
pub fn checkpoint_ref(session_id: &str, turn: u32) -> String {
    let safe: String = session_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{REF_PREFIX}/{safe}/{turn}")
}

/// Pure: ref prefix listing every checkpoint of `session_id`.
pub fn checkpoint_ref_prefix(session_id: &str) -> String {
    let safe: String = session_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{REF_PREFIX}/{safe}/")
}

/// Pure: parse `git for-each-ref` lines (`ref\tsha\tiso\tsubject`) sorted by turn ascending.
pub fn parse_checkpoints(raw: &str) -> Vec<SessionCheckpoint> {
    let mut list: Vec<SessionCheckpoint> = raw
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\t');
            let ref_name = parts.next()?.trim();
            let sha = parts.next()?.trim();
            let created_at = parts.next()?.trim();
            let subject = parts.next().unwrap_or_default().trim();
            let turn_str = ref_name.rsplit('/').next()?;
            let turn = turn_str.parse::<u32>().ok()?;
            if sha.is_empty() {
                return None;
            }
            let label = subject
                .strip_prefix(&format!("aidp checkpoint {turn}: "))
                .unwrap_or(subject)
                .to_string();
            Some(SessionCheckpoint {
                turn,
                sha: sha.to_string(),
                ref_name: ref_name.to_string(),
                created_at: created_at.to_string(),
                label,
            })
        })
        .collect();
    list.sort_by_key(|item| item.turn);
    list
}

/// Pure: whether a worktree rewind is allowed.
pub fn rewind_guard(
    in_git_repo: bool,
    is_worktree: bool,
    is_live: bool,
) -> Result<(), &'static str> {
    if !in_git_repo {
        return Err(BLOCKED_NOT_GIT);
    }
    if !is_worktree {
        return Err(BLOCKED_MAIN_WORKTREE);
    }
    if is_live {
        return Err(BLOCKED_LIVE_SESSION);
    }
    Ok(())
}

fn compact_label(label: &str) -> String {
    let first = label.lines().next().unwrap_or_default().trim();
    let truncated: String = first.chars().take(MAX_LABEL_CHARS).collect();
    if truncated.is_empty() {
        "tour".to_string()
    } else {
        truncated
    }
}

fn run_git(cwd: &Path, args: &[&str], extra_env: &[(&str, &str)]) -> anyhow::Result<String> {
    let mut spec = ProcessSpec::new(GIT_PROGRAM)
        .args(args.iter().map(|s| (*s).to_string()))
        .cwd(cwd.to_path_buf());
    for (k, v) in extra_env {
        spec.envs.insert((*k).to_string(), (*v).to_string());
    }
    let out = OsProcessRunner.output(&spec)?;
    if !out.status.success() {
        bail!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

struct TempIndex(PathBuf);
impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Captures the current worktree (tracked + untracked, excluding gitignored) onto a private ref
/// without modifying the user's branch or `.git/index`.
pub fn create_checkpoint(
    cwd: &Path,
    session_id: &str,
    turn: u32,
    label: &str,
) -> anyhow::Result<SessionCheckpoint> {
    if !cwd.is_dir() {
        bail!("workspace directory does not exist");
    }
    let head_sha = run_git(cwd, &["rev-parse", "--verify", "HEAD"], &[]).ok();
    let idx_path = std::env::temp_dir().join(format!(
        "aidp-ckpt-{session_id}-{turn}-{}.idx",
        std::process::id()
    ));
    let _cleanup = TempIndex(idx_path.clone());
    let idx_str = idx_path.to_string_lossy().to_string();
    let idx_env = [(ENV_GIT_INDEX_FILE, idx_str.as_str())];
    if let Some(head) = head_sha.as_deref() {
        run_git(cwd, &["read-tree", head], &idx_env)?;
    }
    run_git(cwd, &["add", "-A"], &idx_env)?;
    let tree_sha = run_git(cwd, &["write-tree"], &idx_env)?;
    let clean_label = compact_label(label);
    let msg = format!("aidp checkpoint {turn}: {clean_label}");
    let mut commit_args = vec!["commit-tree", tree_sha.as_str()];
    if let Some(head) = head_sha.as_deref() {
        commit_args.push("-p");
        commit_args.push(head);
    }
    commit_args.push("-m");
    commit_args.push(msg.as_str());
    let commit_env = [
        (ENV_GIT_AUTHOR_NAME, CHECKPOINT_AUTHOR),
        (ENV_GIT_AUTHOR_EMAIL, CHECKPOINT_EMAIL),
        (ENV_GIT_COMMITTER_NAME, CHECKPOINT_AUTHOR),
        (ENV_GIT_COMMITTER_EMAIL, CHECKPOINT_EMAIL),
    ];
    let commit_sha = run_git(cwd, &commit_args, &commit_env)?;
    let ref_name = checkpoint_ref(session_id, turn);
    run_git(
        cwd,
        &["update-ref", ref_name.as_str(), commit_sha.as_str()],
        &[],
    )
    .context("cannot update checkpoint ref")?;
    Ok(SessionCheckpoint {
        turn,
        sha: commit_sha,
        ref_name,
        created_at: crate::time::now_iso(),
        label: clean_label,
    })
}

/// Lists every checkpoint ref stored for `session_id` in `cwd`, sorted by turn ascending.
pub fn list_checkpoints(cwd: &Path, session_id: &str) -> Vec<SessionCheckpoint> {
    if !cwd.is_dir() {
        return Vec::new();
    }
    let prefix = checkpoint_ref_prefix(session_id);
    let Ok(raw) = run_git(
        cwd,
        &[
            "for-each-ref",
            "--sort=creatordate",
            "--format=%(refname)%09%(objectname)%09%(creatordate:iso-strict)%09%(contents:subject)",
            prefix.as_str(),
        ],
        &[],
    ) else {
        return Vec::new();
    };
    parse_checkpoints(&raw)
}

/// Restores the worktree files to `sha` without moving HEAD or the working branch.
pub fn restore_worktree(cwd: &Path, sha: &str) -> anyhow::Result<()> {
    if sha.trim().is_empty() {
        return Err(anyhow!("empty checkpoint sha"));
    }
    run_git(
        cwd,
        &["restore", &format!("--source={sha}"), "--worktree", "."],
        &[],
    )?;
    run_git(cwd, &["clean", "-fd"], &[])?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/unit/session_checkpoints_tests.rs"]
mod tests;

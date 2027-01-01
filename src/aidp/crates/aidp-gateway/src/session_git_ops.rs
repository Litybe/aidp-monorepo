//! Stage, unstage, revert and commit for the session review pane.

use aidp_core::tool_client::{ToolClient, ToolError};
use aidp_gateway_base::models::constants::session_git_ops::{
    ADD_ARGS, COMMIT_ARGS, ERR_GIT_FAILED, REVERT_ARGS, UNSTAGE_ARGS,
};
use std::path::{Component, Path};

/// Accepts only a repository-relative path that cannot be read as a flag or escape the repository.
pub fn validate_rel_path(path: &str) -> Result<&str, &'static str> {
    if path.trim().is_empty() {
        Err("path is empty")
    } else if path.contains('\0') {
        Err("path must not contain NUL")
    } else if path.starts_with('-') {
        Err("path must not start with '-'")
    } else if Path::new(path)
        .components()
        .any(|part| part == Component::ParentDir)
    {
        Err("path must not contain '..'")
    } else if Path::new(path).is_absolute()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.as_bytes().get(1) == Some(&b':')
    {
        Err("path must be relative")
    } else if Path::new(path)
        .components()
        .all(|component| component == Component::CurDir)
    {
        Err("path must name a file, not the repository root")
    } else {
        Ok(path)
    }
}

fn run(cwd: &Path, args: &[&str], tail: &str) -> Result<String, String> {
    ToolClient::git(&*aidp_core::host_runner::current(), cwd)
        .text(&[args, &[tail]].concat())
        .map_err(|error| match error {
            ToolError::NotStarted { source, .. } => format!("{ERR_GIT_FAILED}: {source}"),
            ToolError::Failed { stderr, .. } if stderr.is_empty() => ERR_GIT_FAILED.to_string(),
            ToolError::Failed { stderr, .. } => stderr,
        })
}

fn run_on_path(cwd: &Path, args: &[&str], path: &str) -> Result<(), String> {
    let path = validate_rel_path(path).map_err(str::to_string)?;
    run(cwd, args, path).map(|_| ())
}

/// `git add -- <path>`.
pub fn stage_file(cwd: &Path, path: &str) -> Result<(), String> {
    run_on_path(cwd, &ADD_ARGS, path)
}

/// `git restore --staged -- <path>`.
pub fn unstage_file(cwd: &Path, path: &str) -> Result<(), String> {
    run_on_path(cwd, &UNSTAGE_ARGS, path)
}

/// `git checkout -- <path>`: discards the unstaged edits of the file.
pub fn revert_file(cwd: &Path, path: &str) -> Result<(), String> {
    run_on_path(cwd, &REVERT_ARGS, path)
}

/// `git commit -m <message>`, returning the first line of git's output.
pub fn commit_staged(cwd: &Path, message: &str) -> Result<String, String> {
    if message.trim().is_empty() {
        return Err("commit message is empty".to_string());
    }
    let out = run(cwd, &COMMIT_ARGS, message)?;
    Ok(out.lines().next().unwrap_or_default().to_string())
}

#[cfg(test)]
#[path = "../tests/unit/session_git_ops_tests.rs"]
mod tests;

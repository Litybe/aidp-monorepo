//! Stage, unstage, revert and commit for the session review pane.

use crate::models::constants::process::GIT_PROGRAM;
use crate::models::constants::session_git_ops::{
    ADD_ARGS, COMMIT_ARGS, ERR_GIT_FAILED, ERR_MESSAGE_EMPTY, ERR_PATH_ABSOLUTE, ERR_PATH_EMPTY,
    ERR_PATH_FLAG, ERR_PATH_NUL, ERR_PATH_TRAVERSAL, REVERT_ARGS, UNSTAGE_ARGS,
};
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner, ProcessSpec};
use std::path::Path;

/// Accepts only a repository-relative path that cannot be read as a flag or escape the repository.
pub fn validate_rel_path(path: &str) -> Result<&str, &'static str> {
    if path.trim().is_empty() {
        Err(ERR_PATH_EMPTY)
    } else if path.contains('\0') {
        Err(ERR_PATH_NUL)
    } else if path.starts_with('-') {
        Err(ERR_PATH_FLAG)
    } else if path.contains("..") {
        Err(ERR_PATH_TRAVERSAL)
    } else if Path::new(path).is_absolute()
        || path.starts_with('/')
        || path.starts_with('\\')
        || path.as_bytes().get(1) == Some(&b':')
    {
        Err(ERR_PATH_ABSOLUTE)
    } else {
        Ok(path)
    }
}

fn run(cwd: &Path, args: &[&str], tail: &str) -> Result<String, String> {
    let spec = ProcessSpec::new(GIT_PROGRAM)
        .args(args.iter().map(|a| a.to_string()).chain([tail.to_string()]))
        .cwd(cwd.to_path_buf());
    let output = OsProcessRunner
        .output(&spec)
        .map_err(|error| format!("{ERR_GIT_FAILED}: {error}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if stderr.is_empty() {
        ERR_GIT_FAILED.to_string()
    } else {
        stderr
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
        return Err(ERR_MESSAGE_EMPTY.to_string());
    }
    let out = run(cwd, &COMMIT_ARGS, message)?;
    Ok(out.lines().next().unwrap_or_default().to_string())
}

#[cfg(test)]
#[path = "../tests/unit/session_git_ops_tests.rs"]
mod tests;

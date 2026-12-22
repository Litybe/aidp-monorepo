//! The few git commands the ready gate runs in the project checkout.

use crate::error::UnityError;
use crate::models::constants::ready::{GIT_CHANGE_DIR, GIT_PROGRAM};
use std::path::Path;
use std::process::Command;

fn command(project: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(aidp_core::program::configured_now(GIT_PROGRAM));
    command.arg(GIT_CHANGE_DIR).arg(project).args(args);
    command
}

/// Trimmed stdout of `git -C project args`; stderr in the error on a non-zero exit.
pub fn git(project: &Path, args: &[&str]) -> Result<String, UnityError> {
    let output = command(project, args)
        .output()
        .map_err(|source| UnityError::Spawn {
            program: GIT_PROGRAM.to_string(),
            source,
        })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(UnityError::Git {
            command: args.join(" "),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }
}

/// Untrimmed stdout of `git -C project args`, for NUL-separated output.
pub fn git_raw(project: &Path, args: &[&str]) -> Result<String, UnityError> {
    let output = command(project, args)
        .output()
        .map_err(|source| UnityError::Spawn {
            program: GIT_PROGRAM.to_string(),
            source,
        })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(UnityError::Git {
            command: args.join(" "),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }
}

/// True when the command exits 0.
pub fn git_succeeds(project: &Path, args: &[&str]) -> bool {
    command(project, args)
        .output()
        .is_ok_and(|output| output.status.success())
}

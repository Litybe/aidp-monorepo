//! The few git commands the ready gate runs in the project checkout.

use crate::error::UnityError;
use aidp_core::process_runner::ProcessRunner;
use aidp_core::tool_client::{ToolClient, ToolError};
use std::path::Path;

fn failure(args: &[&str], error: ToolError) -> UnityError {
    match error {
        ToolError::NotStarted { command, source } => UnityError::Spawn {
            program: command,
            source,
        },
        ToolError::Failed { stderr, .. } => UnityError::Git {
            command: args.join(" "),
            stderr,
        },
    }
}

/// Trimmed stdout of `git args` run in `project`; stderr in the error on a non-zero exit.
pub fn git(
    runner: &dyn ProcessRunner,
    project: &Path,
    args: &[&str],
) -> Result<String, UnityError> {
    git_raw(runner, project, args).map(|text| text.trim().to_string())
}

/// Untrimmed stdout of `git args` run in `project`, for NUL-separated output.
pub fn git_raw(
    runner: &dyn ProcessRunner,
    project: &Path,
    args: &[&str],
) -> Result<String, UnityError> {
    ToolClient::git(runner, project)
        .raw(args)
        .map_err(|error| failure(args, error))
}

/// True when the command exits 0.
pub fn git_succeeds(runner: &dyn ProcessRunner, project: &Path, args: &[&str]) -> bool {
    ToolClient::git(runner, project).succeeds(args)
}

//! Runs one child process to its end, stopping its whole tree past a deadline.

use crate::error::UnityError;
use aidp_core::bounded_process::finish_within;
use aidp_core::process_runner::spawn_owned;
use std::process::{Command, Stdio};
use std::time::Duration;

/// The exit code of `command` (stdio silenced); `Timeout` after `timeout_seconds`.
pub fn run_with_timeout(command: &mut Command, timeout_seconds: u64) -> Result<i32, UnityError> {
    let program = command.get_program().to_string_lossy().into_owned();
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = spawn_owned(command).map_err(|source| UnityError::Spawn { program, source })?;
    finish_within(&mut *child, Duration::from_secs(timeout_seconds))?
        .code
        .ok_or(UnityError::Timeout {
            seconds: timeout_seconds,
        })
}

//! Runs one child process to its end, killing it past a deadline.

use crate::error::UnityError;
use crate::models::constants::batch::{EXIT_UNKNOWN, PROCESS_POLL_MILLIS};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The exit code of `command` (stdio silenced); `Timeout` after `timeout_seconds`.
pub fn run_with_timeout(command: &mut Command, timeout_seconds: u64) -> Result<i32, UnityError> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| UnityError::Spawn { program, source })?;
    let deadline = Instant::now() + Duration::from_secs(timeout_seconds);
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.code().unwrap_or(EXIT_UNKNOWN));
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(UnityError::Timeout {
                seconds: timeout_seconds,
            });
        }
        std::thread::sleep(Duration::from_millis(PROCESS_POLL_MILLIS));
    }
}

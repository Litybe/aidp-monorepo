//! The pipes and the exit of a provider's child process.

use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Command;
use std::sync::{mpsc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use aidp_agents::redact::redact_text;
use aidp_core::bounded_process::run_bounded;
use aidp_core::process_runner::SpawnedChild;
use aidp_core::sync::lock;
use aidp_util::text;

use crate::models::constants::child_process::{
    CHILD_EXIT_POLL_INTERVAL, STDERR_READ_BYTES, STDERR_TAIL_CHARS,
};

/// Waits for the child in `slot` to exit, holding its mutex only for each poll so a cancel can still kill it.
/// `None` when the slot is empty or `try_wait` fails.
pub fn wait_for_child(slot: &Mutex<Option<Box<dyn SpawnedChild>>>) -> Option<i32> {
    loop {
        let polled = {
            let mut guard = lock(slot);
            let running = guard.as_mut()?;
            let polled = running.try_wait();
            if !matches!(polled, Ok(None)) {
                guard.take();
            }
            polled
        };
        match polled {
            Ok(Some(code)) => return Some(code),
            Ok(None) => thread::sleep(CHILD_EXIT_POLL_INTERVAL),
            Err(_) => return None,
        }
    }
}

/// Keeps the end of the child's stderr, draining it so the child never blocks on it.
pub fn collect_stderr(
    stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
    log_message: &'static str,
) -> JoinHandle<String> {
    collect_stderr_lines(stderr, secrets, log_message, |_| {})
}

/// Like [`collect_stderr`], handing every complete line to `on_line` as it arrives.
pub fn collect_stderr_lines(
    mut stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
    log_message: &'static str,
    mut on_line: impl FnMut(&str) + Send + 'static,
) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut tail = String::new();
        let mut pending = String::new();
        let mut chunk = vec![0u8; STDERR_READ_BYTES];
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    let text = String::from_utf8_lossy(&chunk[..count]);
                    tail.push_str(&text);
                    tail = text::tail(&tail, STDERR_TAIL_CHARS).to_string();
                    pending.push_str(&text);
                    while let Some(end) = pending.find('\n') {
                        let line: String = pending.drain(..=end).collect();
                        on_line(line.trim_end());
                    }
                }
            }
        }
        let tail = redact_text(&secrets, &tail);
        tracing::debug!(stderr = %tail, "{log_message}");
        tail
    })
}

/// Sends each stdout line, as bytes, until the stream ends; the pump decodes them.
pub fn read_lines(stdout: Box<dyn Read + Send>, lines: mpsc::Sender<Vec<u8>>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        loop {
            let mut line = Vec::new();
            match reader.read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if lines.send(line).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

/// What `program args` prints with `env`; none when it cannot start or outlasts `timeout`.
pub fn run_listing(
    program: &Path,
    args: &[&str],
    env: &[(String, String)],
    timeout: Duration,
) -> Option<String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .envs(env.iter().map(|(name, value)| (name, value)));
    let output = run_bounded(&mut command, timeout).ok()?;
    (!output.timed_out()).then(|| output.stdout_text())
}

#[cfg(test)]
#[path = "../tests/unit/streams_tests.rs"]
mod tests;

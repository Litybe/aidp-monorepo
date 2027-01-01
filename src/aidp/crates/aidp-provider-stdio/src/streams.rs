//! The pipes and the exit of a provider's child process.

use std::io::{BufRead, BufReader, Read};
use std::ops::ControlFlow;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use aidp_agents::models::constants::child_process::INPUT_CLOSED_MESSAGE;
use aidp_agents::models::enums::agent_error::AgentError;
use aidp_agents::redact::redact_text;
use aidp_core::bounded_process::{run_bounded, BoundedOutput};
use aidp_util::text;

use crate::models::constants::child_process::{
    EXIT_GRACE, PUMP_POLL, STDERR_LINE_BYTES, STDERR_READ_BYTES, STDERR_TAIL_CHARS,
};
use crate::models::enums::usage_error::UsageError;

/// Keeps the end of the child's stderr, draining it so the child never blocks on it.
pub fn collect_stderr(
    stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
    log_message: &'static str,
) -> JoinHandle<String> {
    collect_stderr_lines(stderr, secrets, log_message, |_| {})
}

/// Like [`collect_stderr`], handing every complete line to `on_line` as it arrives.
/// A line longer than `STDERR_LINE_BYTES` only reaches the tail.
pub fn collect_stderr_lines(
    mut stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
    log_message: &'static str,
    mut on_line: impl FnMut(&str) + Send + 'static,
) -> JoinHandle<String> {
    thread::spawn(move || {
        let longest = secrets.iter().map(|secret| secret.chars().count()).max();
        let longest = longest.unwrap_or(0);
        let window = STDERR_TAIL_CHARS + longest;
        let mut tail = String::new();
        let mut cut = false;
        let mut pending = Vec::new();
        let mut overlong = false;
        let mut chunk = vec![0u8; STDERR_READ_BYTES];
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    pending.extend_from_slice(&chunk[..count]);
                    while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
                        let line: Vec<u8> = pending.drain(..=end).collect();
                        let line = String::from_utf8_lossy(&line);
                        cut |= keep_end(&mut tail, &line, window);
                        if !std::mem::take(&mut overlong) {
                            on_line(line.trim_end());
                        }
                    }
                    if pending.len() > STDERR_LINE_BYTES {
                        let end = last_char_start(&pending);
                        let part: Vec<u8> = pending.drain(..end).collect();
                        cut |= keep_end(&mut tail, &String::from_utf8_lossy(&part), window);
                        overlong = true;
                    }
                }
            }
        }
        cut |= keep_end(&mut tail, &String::from_utf8_lossy(&pending), window);
        let mut tail = redact_text(&secrets, &tail);
        if cut {
            tail = tail.chars().skip(longest.saturating_sub(1)).collect();
        }
        let tail = text::tail(&tail, STDERR_TAIL_CHARS).to_string();
        tracing::debug!(stderr = %tail, "{log_message}");
        tail
    })
}

/// Appends `text` and keeps the last `chars` characters of `tail`; true when some were dropped.
fn keep_end(tail: &mut String, text: &str, chars: usize) -> bool {
    tail.push_str(text);
    let dropped = tail.len() - text::tail(tail, chars).len();
    tail.drain(..dropped);
    dropped > 0
}

/// Where the last character of `bytes` starts, so that a cut there splits none.
fn last_char_start(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .rposition(|byte| byte & 0b1100_0000 != 0b1000_0000)
        .filter(|start| *start > 0)
        .unwrap_or(bytes.len())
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

/// Hands `on_poll` each line, then `None` and whether the child exited on each silent poll, until
/// stdout ends, the child has been gone for the grace period (`None`), or `on_poll` breaks.
pub fn read_until_end<T>(
    lines: &mpsc::Receiver<Vec<u8>>,
    mut child_exited: impl FnMut() -> bool,
    mut on_poll: impl FnMut(Option<&[u8]>, bool) -> ControlFlow<T>,
) -> Option<T> {
    let mut exited_at: Option<Instant> = None;
    loop {
        let step = match lines.recv_timeout(PUMP_POLL) {
            Ok(bytes) => on_poll(Some(&bytes), exited_at.is_some()),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => {
                if exited_at.is_none() && child_exited() {
                    exited_at = Some(Instant::now());
                }
                if exited_at.is_some_and(|at| at.elapsed() >= EXIT_GRACE) {
                    while let Ok(bytes) = lines.try_recv() {
                        if let ControlFlow::Break(value) = on_poll(Some(&bytes), true) {
                            return Some(value);
                        }
                    }
                    return None;
                }
                on_poll(None, exited_at.is_some())
            }
        };
        if let ControlFlow::Break(value) = step {
            return Some(value);
        }
    }
}

/// The error of a write to an agent whose input is closed.
pub fn closed_input() -> AgentError {
    AgentError::Io(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        INPUT_CLOSED_MESSAGE,
    ))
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

/// The stdout of `program args` run with `env` that exited with success within `timeout`.
pub fn run_usage(
    program: &Path,
    args: &[&str],
    env: &[(String, String)],
    timeout: Duration,
) -> Result<String, UsageError> {
    let mut command = Command::new(program);
    command
        .args(args)
        .envs(env.iter().map(|(name, value)| (name, value)));
    usage_end(run_bounded(&mut command, timeout).map_err(UsageError::Launch)?)
}

fn usage_end(output: BoundedOutput) -> Result<String, UsageError> {
    let stdout = output.stdout_text();
    if output.timed_out() {
        return Err(UsageError::TimedOut { stdout });
    }
    if !output.success() {
        return Err(UsageError::Failed { stdout });
    }
    Ok(stdout)
}

/// What the collector gathered, or nothing when a process left behind still holds the pipe after `grace`.
pub fn join_within(collector: Option<JoinHandle<String>>, grace: Duration) -> String {
    let Some(collector) = collector else {
        return String::new();
    };
    let deadline = Instant::now() + grace;
    while !collector.is_finished() {
        if Instant::now() >= deadline {
            return String::new();
        }
        thread::sleep(PUMP_POLL);
    }
    collector.join().unwrap_or_default()
}

#[cfg(test)]
#[path = "../tests/unit/streams_tests.rs"]
mod tests;

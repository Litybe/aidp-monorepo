//! Runs a child to its end within a time limit; past it the whole process tree is stopped.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::models::constants::process_tree::{
    BOUNDED_EXIT_POLL, DRAIN_GRACE, DRAIN_READ_BYTES, FIRST_EXIT_POLL, MAX_CAPTURED_BYTES,
};
use crate::models::process::ProcessSpec;
use crate::models::process_timed_out::ProcessTimedOut;
use crate::process_runner::{spawn_owned, SpawnedChild};
use aidp_util::sync::lock;

/// How a bounded child ended, and the last [`MAX_CAPTURED_BYTES`] of each piped stream.
#[derive(Debug)]
pub struct BoundedOutput {
    /// The exit code; `None` when the child was stopped at its limit.
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl BoundedOutput {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    pub fn timed_out(&self) -> bool {
        self.code.is_none()
    }

    pub fn stdout_text(&self) -> String {
        String::from_utf8_lossy(&self.stdout).into_owned()
    }

    pub fn stderr_text(&self) -> String {
        String::from_utf8_lossy(&self.stderr).into_owned()
    }
}

/// Bytes read so far from one stream, and a signal sent when the stream ends.
struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    ended: Receiver<()>,
}

fn keep_last(bytes: &mut Vec<u8>, count: usize) {
    let excess = bytes.len().saturating_sub(count);
    bytes.drain(..excess);
}

fn drain(stream: Option<Box<dyn Read + Send>>, keep: usize) -> Option<Drain> {
    let mut stream = stream?;
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let (sender, ended) = channel();
    let sink = bytes.clone();
    thread::spawn(move || {
        let mut chunk = vec![0u8; DRAIN_READ_BYTES];
        loop {
            let count = match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            };
            let mut collected = lock(&sink);
            collected.extend_from_slice(&chunk[..count]);
            if collected.len() > keep.saturating_mul(2) {
                keep_last(&mut collected, keep);
            }
        }
        let _ = sender.send(());
    });
    Some(Drain { bytes, ended })
}

/// What was read, waiting until `deadline` for the stream to end: a surviving grandchild may hold it.
fn collect(drain: Option<Drain>, deadline: Instant, keep: usize) -> Vec<u8> {
    let Some(drain) = drain else {
        return Vec::new();
    };
    let _ = drain
        .ended
        .recv_timeout(deadline.saturating_duration_since(Instant::now()));
    let mut bytes = std::mem::take(&mut *lock(&drain.bytes));
    keep_last(&mut bytes, keep);
    bytes
}

fn stop(child: &mut dyn SpawnedChild) -> std::io::Result<()> {
    if let Err(error) = child.kill_tree() {
        if child.kill().is_ok() {
            let _ = child.wait();
        }
        return Err(error);
    }
    child.wait().map(|_| ())
}

/// The exit code of `child`, or `None` once it was stopped at `limit`.
fn exit_within(child: &mut dyn SpawnedChild, limit: Duration) -> std::io::Result<Option<i32>> {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(code)) => return Ok(Some(code)),
            Ok(None) if started.elapsed() >= limit => return stop(child).map(|()| None),
            Ok(None) => {
                thread::sleep((started.elapsed() / 16).clamp(FIRST_EXIT_POLL, BOUNDED_EXIT_POLL))
            }
            Err(error) => {
                let _ = stop(child);
                return Err(error);
            }
        }
    }
}

/// Waits for a started child while reading its piped streams.
/// An error means the child could not be watched or its tree could not be stopped.
pub fn finish_within(
    child: &mut dyn SpawnedChild,
    limit: Duration,
) -> std::io::Result<BoundedOutput> {
    finish_keeping(child, limit, MAX_CAPTURED_BYTES)
}

fn finish_keeping(
    child: &mut dyn SpawnedChild,
    limit: Duration,
    keep: usize,
) -> std::io::Result<BoundedOutput> {
    let stdout = drain(child.take_stdout(), keep);
    let stderr = drain(child.take_stderr(), keep);
    let code = exit_within(child, limit)?;
    let deadline = Instant::now() + DRAIN_GRACE;
    Ok(BoundedOutput {
        code,
        stdout: collect(stdout, deadline, keep),
        stderr: collect(stderr, deadline, keep),
    })
}

/// [`finish_within`] under `spec.timeout` with whole streams; past it, a [`ProcessTimedOut`] error.
pub fn finish_whole(
    child: &mut dyn SpawnedChild,
    spec: &ProcessSpec,
) -> std::io::Result<BoundedOutput> {
    let limit = spec.timeout.unwrap_or(Duration::MAX);
    let finished = finish_keeping(child, limit, usize::MAX)?;
    if finished.timed_out() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            ProcessTimedOut {
                program: spec.program.clone(),
                limit,
            },
        ));
    }
    Ok(finished)
}

/// Runs `command` without a window or input, both outputs captured, for at most `limit`.
pub fn run_bounded(command: &mut Command, limit: Duration) -> std::io::Result<BoundedOutput> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    finish_within(&mut *spawn_owned(command)?, limit)
}

#[cfg(test)]
#[path = "../tests/unit/bounded_process_tests.rs"]
mod tests;

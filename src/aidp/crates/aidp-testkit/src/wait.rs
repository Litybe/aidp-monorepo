//! Polls a condition until it holds, for tests that watch another thread or process.

use std::fmt::Debug;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// The first value `probe` returns; panics naming `what` once `timeout` has passed.
pub fn wait_for<T>(what: &str, timeout: Duration, probe: impl FnMut() -> Option<T>) -> T {
    match poll(timeout, probe) {
        Some(value) => value,
        None => panic!("timed out after {timeout:?}: {what}"),
    }
}

/// Returns once `done` holds; panics naming `what` once `timeout` has passed.
pub fn wait_until(what: &str, timeout: Duration, mut done: impl FnMut() -> bool) {
    wait_for(what, timeout, || done().then_some(()));
}

/// Whether `done` holds before `timeout` has passed.
pub fn holds_within(timeout: Duration, mut done: impl FnMut() -> bool) -> bool {
    poll(timeout, || done().then_some(())).is_some()
}

/// Receives until `done` accepts a value, the last of the result; panics past `timeout` with what came.
pub fn drain_until<T: Debug>(
    receiver: &Receiver<T>,
    timeout: Duration,
    done: impl Fn(&T) -> bool,
) -> Vec<T> {
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        let left = deadline.saturating_duration_since(Instant::now());
        let Ok(value) = receiver.recv_timeout(left) else {
            break;
        };
        let stop = done(&value);
        seen.push(value);
        if stop {
            return seen;
        }
    }
    panic!("timed out; seen so far: {seen:?}");
}

fn poll<T>(timeout: Duration, mut probe: impl FnMut() -> Option<T>) -> Option<T> {
    let started = Instant::now();
    loop {
        let found = probe();
        if found.is_some() || started.elapsed() >= timeout {
            return found;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
#[path = "../tests/unit/wait_tests.rs"]
mod tests;

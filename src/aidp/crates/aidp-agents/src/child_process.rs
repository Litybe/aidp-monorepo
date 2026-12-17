//! Child-process helpers of the one-prompt CLI providers.

use std::io::Read;
use std::sync::Mutex;
use std::thread::{self, JoinHandle};

use crate::models::constants::child_process::{
    CHILD_EXIT_POLL_INTERVAL, STDERR_READ_BYTES, STDERR_TAIL_CHARS,
};
use crate::redact::redact_text;

/// The last `count` characters of `text`, for a failure message.
pub fn tail_chars(text: &str, count: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    characters[characters.len().saturating_sub(count)..]
        .iter()
        .collect()
}

/// Waits for the child in `slot` to exit, holding its mutex only for each poll so a cancel can still kill it.
/// `None` when the slot is empty or `try_wait` fails.
pub fn wait_for_child<C>(
    slot: &Mutex<Option<C>>,
    try_wait: impl Fn(&mut C) -> std::io::Result<Option<i32>>,
) -> Option<i32> {
    loop {
        let polled = {
            let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let running = guard.as_mut()?;
            let polled = try_wait(running);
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
    mut stderr: Box<dyn Read + Send>,
    secrets: Vec<String>,
    log_message: &'static str,
) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut tail = String::new();
        let mut chunk = vec![0u8; STDERR_READ_BYTES];
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    tail.push_str(&String::from_utf8_lossy(&chunk[..count]));
                    tail = tail_chars(&tail, STDERR_TAIL_CHARS);
                }
            }
        }
        let tail = redact_text(&secrets, &tail);
        tracing::debug!(stderr = %tail, "{log_message}");
        tail
    })
}

#[cfg(test)]
#[path = "../tests/unit/child_process_tests.rs"]
mod tests;

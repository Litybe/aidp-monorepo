//! Runs the command action of an automation through the process runner.
//! The child gets the run context as environment variables, never as a template.

use crate::models::constants::automation_command::{
    DRAIN_GRACE, DRAIN_READ_BYTES, ENV_AUTOMATION_CONTEXT, ENV_AUTOMATION_ID,
    ENV_AUTOMATION_RUN_ID, EXIT_POLL_INTERVAL, MAX_COLLECTED_BYTES, MAX_CONTEXT_ENV_CHARS,
    OUTPUT_TAIL_CHARS,
};
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner, ProcessSpec};
use aidp_core::sync::lock;
use std::collections::BTreeMap;
use std::io::Read;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// What a command ended with, and the tail of its combined output.
pub(crate) struct CommandResult {
    pub(crate) exit: CommandExit,
    pub(crate) output_tail: String,
}

pub(crate) enum CommandExit {
    Code(i32),
    TimedOut,
    Failed(String),
}

/// What to run: no shell, the program and arguments are passed as given.
pub(crate) struct CommandInvocation<'a> {
    pub(crate) program: &'a str,
    pub(crate) args: &'a [String],
    pub(crate) cwd: Option<&'a str>,
    pub(crate) env: Option<&'a BTreeMap<String, String>>,
    pub(crate) timeout: Duration,
    pub(crate) automation_id: &'a str,
    pub(crate) run_id: &'a str,
    pub(crate) context: &'a str,
}

/// Bytes read so far from one stream, and a signal sent when the stream ends.
struct Drain {
    bytes: Arc<Mutex<Vec<u8>>>,
    ended: Receiver<()>,
}

fn drain(stream: Option<Box<dyn Read + Send>>) -> Drain {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let (sender, ended) = channel();
    let sink = bytes.clone();
    thread::spawn(move || {
        if let Some(mut stream) = stream {
            let mut chunk = vec![0u8; DRAIN_READ_BYTES];
            while let Ok(count) = stream.read(&mut chunk) {
                if count == 0 {
                    break;
                }
                let mut collected = lock(&sink);
                collected.extend_from_slice(&chunk[..count]);
                let excess = collected.len().saturating_sub(MAX_COLLECTED_BYTES);
                collected.drain(..excess);
            }
        }
        let _ = sender.send(());
    });
    Drain { bytes, ended }
}

impl Drain {
    /// What was read, waiting until `deadline` for the stream to end.
    fn collect(self, deadline: Instant) -> Vec<u8> {
        let _ = self
            .ended
            .recv_timeout(deadline.saturating_duration_since(Instant::now()));
        std::mem::take(&mut *lock(&self.bytes))
    }
}

/// The context as the child's environment value; `None` when it is too long for an environment.
pub(crate) fn context_env_value(context: &str) -> Option<&str> {
    (context.chars().count() <= MAX_CONTEXT_ENV_CHARS).then_some(context)
}

/// The last [`OUTPUT_TAIL_CHARS`] characters of `text`.
fn tail(text: &str) -> String {
    let count = text.chars().count();
    text.chars()
        .skip(count.saturating_sub(OUTPUT_TAIL_CHARS))
        .collect()
}

pub(crate) fn run_command(invocation: &CommandInvocation) -> CommandResult {
    let mut envs = invocation.env.cloned().unwrap_or_default();
    envs.insert(
        ENV_AUTOMATION_ID.to_string(),
        invocation.automation_id.to_string(),
    );
    envs.insert(
        ENV_AUTOMATION_RUN_ID.to_string(),
        invocation.run_id.to_string(),
    );
    if let Some(context) = context_env_value(invocation.context) {
        envs.insert(ENV_AUTOMATION_CONTEXT.to_string(), context.to_string());
    }
    let spec = ProcessSpec {
        program: invocation.program.to_string(),
        args: invocation.args.to_vec(),
        cwd: invocation.cwd.map(Into::into),
        envs,
        piped_stdout: true,
        piped_stderr: true,
        owned_process_group: true,
        ..ProcessSpec::default()
    };
    let mut child = match OsProcessRunner.spawn(&spec) {
        Ok(child) => child,
        Err(error) => {
            return CommandResult {
                exit: CommandExit::Failed(error.to_string()),
                output_tail: String::new(),
            }
        }
    };
    let stdout = drain(child.take_stdout());
    let stderr = drain(child.take_stderr());
    let deadline = Instant::now() + invocation.timeout;
    let exit = loop {
        match child.try_wait() {
            Ok(Some(code)) => break CommandExit::Code(code),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill_tree();
                let _ = child.wait();
                break CommandExit::TimedOut;
            }
            Ok(None) => thread::sleep(EXIT_POLL_INTERVAL),
            Err(error) => {
                let _ = child.kill_tree();
                let _ = child.wait();
                break CommandExit::Failed(error.to_string());
            }
        }
    };
    let drain_deadline = Instant::now() + DRAIN_GRACE;
    let mut combined = stdout.collect(drain_deadline);
    combined.extend(stderr.collect(drain_deadline));
    CommandResult {
        exit,
        output_tail: tail(String::from_utf8_lossy(&combined).trim()),
    }
}

#[cfg(test)]
#[path = "../tests/unit/automation_command_tests.rs"]
mod tests;

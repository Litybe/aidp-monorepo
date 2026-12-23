//! Runs the command action of an automation through the process runner.
//! The child gets the run context as environment variables, never as a template.

use crate::models::constants::automation_command::{
    ENV_AUTOMATION_CONTEXT, ENV_AUTOMATION_ID, ENV_AUTOMATION_RUN_ID, MAX_CONTEXT_ENV_CHARS,
    OUTPUT_TAIL_CHARS,
};
use aidp_core::bounded_process::finish_within;
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner, ProcessSpec};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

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

/// The context as the child's environment value; `None` when it is too long for an environment.
static COMMAND_RUNNER: OnceLock<Mutex<Option<Arc<dyn ProcessRunner>>>> = OnceLock::new();

/// Restores the previous automation command runner override on drop.
pub struct RunnerGuard {
    previous: Option<Arc<dyn ProcessRunner>>,
}

impl Drop for RunnerGuard {
    fn drop(&mut self) {
        if let Ok(mut slot) = COMMAND_RUNNER.get_or_init(|| Mutex::new(None)).lock() {
            *slot = self.previous.take();
        }
    }
}

/// Installs `runner` for automation command actions in this process until the guard drops.
pub fn install_runner(runner: Arc<dyn ProcessRunner>) -> RunnerGuard {
    let previous = COMMAND_RUNNER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|mut slot| slot.replace(runner));
    RunnerGuard { previous }
}

fn installed_runner() -> Option<Arc<dyn ProcessRunner>> {
    COMMAND_RUNNER
        .get_or_init(|| Mutex::new(None))
        .lock()
        .ok()
        .and_then(|slot| slot.clone())
}

pub(crate) fn context_env_value(context: &str) -> Option<&str> {
    (context.chars().count() <= MAX_CONTEXT_ENV_CHARS).then_some(context)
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
    let spawned = match installed_runner() {
        Some(runner) => runner.spawn(&spec),
        None => OsProcessRunner.spawn(&spec),
    };
    let finished = spawned.and_then(|mut child| finish_within(&mut *child, invocation.timeout));
    let output = match finished {
        Ok(output) => output,
        Err(error) => {
            return CommandResult {
                exit: CommandExit::Failed(error.to_string()),
                output_tail: String::new(),
            }
        }
    };
    let exit = output.code.map_or(CommandExit::TimedOut, CommandExit::Code);
    let mut combined = output.stdout;
    combined.extend(output.stderr);
    CommandResult {
        exit,
        output_tail: aidp_util::text::tail(
            String::from_utf8_lossy(&combined).trim(),
            OUTPUT_TAIL_CHARS,
        )
        .to_string(),
    }
}

#[cfg(test)]
#[path = "../tests/unit/automation_command_tests.rs"]
mod tests;

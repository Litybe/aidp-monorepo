//! Runs the command action of an automation through the process runner.
//! The child gets the run context as environment variables, never as a template.

use crate::models::constants::automation_command::{MAX_CONTEXT_ENV_CHARS, OUTPUT_TAIL_CHARS};
use aidp_core::bounded_process::finish_within;
use aidp_core::process_runner::ProcessSpec;
use aidp_util::env::{AUTOMATION_CONTEXT_ENV, AUTOMATION_ID_ENV, AUTOMATION_RUN_ID_ENV};
use std::collections::BTreeMap;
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

pub use aidp_core::host_runner::install as install_runner;

/// The context as the child's environment value; `None` when it is too long for an environment.
pub(crate) fn context_env_value(context: &str) -> Option<&str> {
    (context.chars().count() <= MAX_CONTEXT_ENV_CHARS).then_some(context)
}

pub(crate) fn run_command(invocation: &CommandInvocation) -> CommandResult {
    let mut envs = invocation.env.cloned().unwrap_or_default();
    envs.insert(
        AUTOMATION_ID_ENV.to_string(),
        invocation.automation_id.to_string(),
    );
    envs.insert(
        AUTOMATION_RUN_ID_ENV.to_string(),
        invocation.run_id.to_string(),
    );
    if let Some(context) = context_env_value(invocation.context) {
        envs.insert(AUTOMATION_CONTEXT_ENV.to_string(), context.to_string());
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
    let spawned = aidp_core::host_runner::current().spawn(&spec);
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

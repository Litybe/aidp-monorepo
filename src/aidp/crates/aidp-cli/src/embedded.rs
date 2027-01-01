//! Runs one command in this process, with injected ports, and captures what it printed.

use crate::ctx::Ctx;
use crate::models::command_output::CommandOutput;
use crate::models::constants::embedded_command::{
    ERROR_PREFIX, LINE_ENDING, SERVER_REFUSAL, THREAD_FAILURE,
};
use crate::{
    args, execute, exit, logging, output, parse_cli_from, split_globals, stdin,
    EmbeddedCommandResult, COMMAND_STACK_BYTES, COMMAND_STARTED, LOG_TARGET,
};
use aidp_core::aidp_binary::AIDP_PROGRAM_NAME;
use aidp_core::models::enums::exit_status::ExitStatus;
use args::gateway::Op as GatewayOp;
use args::Cmd;
use std::path::PathBuf;
use std::sync::Arc;

/// Optional ports and standard input injected into [`execute_embedded_with`].
#[derive(Default)]
pub struct EmbeddedPorts {
    pub cwd: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub skill_root: Option<PathBuf>,
    pub clock: Option<Box<dyn aidp_core::clock::Clock>>,
    pub git: Option<Box<dyn aidp_core::git::Git>>,
    pub runner: Option<Arc<dyn aidp_core::process_runner::ProcessRunner>>,
    pub stdin: Option<Vec<u8>>,
    /// Adds the logs of the command to its stderr, as the binary does.
    pub capture_logs: bool,
}

/// Executes arguments excluding argv[0], without global logging initialization or stream emission.
pub fn execute_embedded(arguments: Vec<String>) -> EmbeddedCommandResult {
    execute_embedded_with(arguments, EmbeddedPorts::default())
}

/// Executes arguments excluding argv[0] with injected context ports and optional stdin.
pub fn execute_embedded_with(
    arguments: Vec<String>,
    ports: EmbeddedPorts,
) -> EmbeddedCommandResult {
    std::thread::Builder::new()
        .stack_size(COMMAND_STACK_BYTES)
        .spawn(move || run_embedded_with(arguments, ports))
        .ok()
        .and_then(|handle| handle.join().ok())
        .unwrap_or_else(|| command_error(ExitStatus::Internal, THREAD_FAILURE))
}

fn run_embedded_with(arguments: Vec<String>, ports: EmbeddedPorts) -> EmbeddedCommandResult {
    let arguments = std::iter::once(AIDP_PROGRAM_NAME.to_string()).chain(arguments);
    let (cli, name) = match parse_cli_from(arguments) {
        Ok(parsed) => parsed,
        Err(error) => {
            let is_stderr = error.use_stderr();
            let exit_code = if is_stderr {
                ExitStatus::Usage
            } else {
                ExitStatus::Success
            };
            return EmbeddedCommandResult {
                exit_code: i32::from(exit_code.code()),
                stdout: if is_stderr {
                    String::new()
                } else {
                    error.to_string()
                },
                stderr: if is_stderr {
                    error.to_string()
                } else {
                    String::new()
                },
            };
        }
    };
    let (globals, command) = split_globals(cli);
    if matches!(
        command,
        Cmd::Gateway {
            op: GatewayOp::Serve { .. }
        } | Cmd::Mock { .. }
    ) {
        return command_error(ExitStatus::PolicyRefusal, SERVER_REFUSAL);
    }
    let logs = ports.capture_logs.then(logging::LogBuffer::default);
    let _log_guard = logs.as_ref().map(|logs| {
        let guard = logging::capture_logs(globals.verbose, logs);
        tracing::info!(target: LOG_TARGET, command = name.as_str(), "{}", COMMAND_STARTED);
        guard
    });
    let _stdin_restore = stdin::inject(ports.stdin);
    let injected = ports.runner.clone();
    let context = Ctx::new(globals).map(|mut ctx| {
        if let Some(cwd) = ports.cwd {
            ctx.cwd = cwd;
        }
        if let Some(home) = ports.home {
            ctx.home = Some(home);
        }
        if let Some(skill_root) = ports.skill_root {
            ctx.explicit_skill_root = Some(skill_root.clone());
            ctx.skill_root = Some(skill_root);
        }
        if let Some(clock) = ports.clock {
            ctx.clock = clock;
        }
        if let Some(git) = ports.git {
            ctx.git = git;
        }
        if let Some(runner) = ports.runner {
            ctx.runner = runner;
        }
        ctx
    });
    let work = || context.and_then(|ctx| execute(&ctx, command));
    let outcome = match injected {
        Some(runner) => aidp_integrations::gh::with_runner(runner, work),
        None => work(),
    };
    let mut result = match outcome {
        Ok(output) => finish_embedded(output),
        Err(error) => command_error(exit::classify(&error), &format!("{error:?}")),
    };
    if let Some(logs) = logs {
        result.stderr.insert_str(0, &logs.text());
    }
    result
}

fn finish_embedded(output: CommandOutput) -> EmbeddedCommandResult {
    match output::capture(&output) {
        Ok((stdout, stderr)) => EmbeddedCommandResult {
            exit_code: output.child_exit.map_or_else(
                || i32::from(exit::exit_status(&output).code()),
                |code| i32::from(u8::try_from(code).unwrap_or(u8::MAX)),
            ),
            stdout,
            stderr,
        },
        Err(error) => command_error(exit::classify(&error), &format!("{error:?}")),
    }
}

fn command_error(status: ExitStatus, message: &str) -> EmbeddedCommandResult {
    EmbeddedCommandResult {
        exit_code: i32::from(status.code()),
        stdout: String::new(),
        stderr: format!("{ERROR_PREFIX}{message}{LINE_ENDING}"),
    }
}

#[cfg(test)]
#[path = "../tests/unit/embedded_command_tests.rs"]
mod embedded_command_tests;

//! The production [`aidp_core::process_runner::ProcessRunner`] for `claude` sessions.
//! Providers consume child stderr without forwarding confidential diagnostics.

use aidp_util::env::CLAUDE_BIN_ENV;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use aidp_agents::models::enums::agent_error::AgentError;
use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{OsProcessRunner, ProcessRunner, SpawnedChild},
};
use aidp_util::env::SKILL_ROOT_ENV;

const SPAWN_ERROR_PREFIX: &str = "cannot start claude";

/// The executable a Claude command runs: `AIDP_CLAUDE_BIN` first, else `program`. An absolute
/// `program` is kept, one with a separator is taken from the daemon's directory, a name from `PATH`.
pub fn claude_program(program: &str) -> Result<PathBuf, AgentError> {
    resolve(program, false)
}

/// [`claude_program`] without the `AIDP_CLAUDE_BIN` override: the program a provider entry names itself.
pub fn claude_pinned_program(program: &str) -> Result<PathBuf, AgentError> {
    resolve(program, true)
}

fn resolve(program: &str, pinned: bool) -> Result<PathBuf, AgentError> {
    let not_found = format!(
        "{program} not found on PATH; set {CLAUDE_BIN_ENV} to the claude executable (e.g. .../claude.cmd on Windows)"
    );
    aidp_provider_stdio::program::resolve(program, pinned, CLAUDE_BIN_ENV, &not_found)
}

/// Build the `program` command without a shell, resolved by [`claude_program`].
/// API-key env vars are stripped unless `AIDP_ALLOW_API_KEY=1`, to ride the Max subscription.
pub fn claude_command(
    program: &str,
    args: &[String],
    cwd: &str,
    extra_env: &[(String, String)],
) -> Result<Command, AgentError> {
    claude_command_removing(
        program,
        args,
        cwd,
        extra_env,
        &crate::claude_credentials::default_removals(),
    )
}

/// [`claude_command`] removing exactly `removals` from the child environment, after `extra_env`.
pub fn claude_command_removing(
    program: &str,
    args: &[String],
    cwd: &str,
    extra_env: &[(String, String)],
    removals: &[String],
) -> Result<Command, AgentError> {
    let mut cmd = Command::new(claude_program(program)?);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(root) = aidp_core::skills::skill_root() {
        cmd.env(SKILL_ROOT_ENV, root);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    for name in removals {
        cmd.env_remove(name);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(aidp_util::programs::CREATE_NO_WINDOW);
    }
    Ok(cmd)
}

/// `spec` with its program resolved and the skill root exported, in a process group of its own.
fn resolved_spec(spec: &ProcessSpec) -> Result<ProcessSpec, AgentError> {
    let program = resolve(&spec.program, spec.pinned_program)?;
    let mut resolved = spec.clone();
    resolved.program = program
        .into_os_string()
        .into_string()
        .map_err(|path| AgentError::Spawn(format!("{path:?} is not valid UTF-8")))?;
    if let Some(root) = aidp_core::skills::skill_root() {
        resolved
            .envs
            .entry(SKILL_ROOT_ENV.to_string())
            .or_insert_with(|| root.to_string_lossy().into_owned());
    }
    resolved.owned_process_group = true;
    Ok(resolved)
}

/// The production [`ProcessRunner`] of `claude` sessions: [`OsProcessRunner`] on the resolved spec.
pub struct ClaudeProcessRunner;

impl ProcessRunner for ClaudeProcessRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        OsProcessRunner.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        if spec.exact_program {
            return OsProcessRunner.spawn(spec);
        }
        let resolved = resolved_spec(spec).map_err(|error| match error {
            AgentError::Spawn(message) => std::io::Error::other(message),
            AgentError::Io(error) => error,
            other => std::io::Error::other(other),
        })?;
        OsProcessRunner.spawn(&resolved).map_err(|error| {
            std::io::Error::new(error.kind(), format!("{SPAWN_ERROR_PREFIX}: {error}"))
        })
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_runner_tests.rs"]
mod claude_runner_tests;

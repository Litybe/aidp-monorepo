//! The production [`aidp_core::process_runner::ProcessRunner`] for `claude` sessions.
//! Providers consume child stderr without forwarding confidential diagnostics.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use aidp_core::models::constants::skills::SKILL_ROOT_ENV;
use aidp_core::process_runner::{kill_tree, wait_for_exit};
use aidp_core::process_runner::{OsProcessRunner, ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_core::sync::lock;
use anyhow::{anyhow, bail};

use crate::models::constants::process::CLAUDE_BIN_ENV;

const SPAWN_ERROR_PREFIX: &str = "cannot start claude";
const DEFAULT_CWD: &str = ".";

/// The executable a Claude command runs: `AIDP_CLAUDE_BIN` first, else `program`. An absolute
/// `program` is kept, one with a separator is taken from the daemon's directory, a name from `PATH`.
pub fn claude_program(program: &str) -> anyhow::Result<PathBuf> {
    match std::env::var(CLAUDE_BIN_ENV).ok().filter(|v| !v.is_empty()) {
        Some(bin) => {
            if !Path::new(&bin).is_absolute() || !Path::new(&bin).is_file() {
                bail!("{CLAUDE_BIN_ENV}={bin} is not an absolute path to a file");
            }
            Ok(PathBuf::from(bin))
        }
        None => claude_pinned_program(program),
    }
}

/// [`claude_program`] without the `AIDP_CLAUDE_BIN` override: the program a provider entry names itself.
pub fn claude_pinned_program(program: &str) -> anyhow::Result<PathBuf> {
    if Path::new(program).is_absolute() {
        return Ok(PathBuf::from(program));
    }
    if program.contains(std::path::is_separator) {
        return Ok(std::env::current_dir()?.join(program));
    }
    aidp_core::program::resolve_program(program).ok_or_else(|| {
        anyhow!(
            "{program} not found on PATH; set {CLAUDE_BIN_ENV} to the claude executable (e.g. .../claude.cmd on Windows)"
        )
    })
}

/// Build the `program` command without a shell, resolved by [`claude_program`].
/// API-key env vars are stripped unless `AIDP_ALLOW_API_KEY=1`, to ride the Max subscription.
pub fn claude_command(
    program: &str,
    args: &[String],
    cwd: &str,
    extra_env: &[(String, String)],
) -> anyhow::Result<Command> {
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
) -> anyhow::Result<Command> {
    claude_command_resolved(claude_program(program)?, args, cwd, extra_env, removals)
}

/// [`claude_command_removing`] of the already resolved `program`.
fn claude_command_resolved(
    program: PathBuf,
    args: &[String],
    cwd: &str,
    extra_env: &[(String, String)],
    removals: &[String],
) -> anyhow::Result<Command> {
    let mut cmd = Command::new(program);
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
        cmd.creation_flags(crate::models::constants::process::CREATE_NO_WINDOW);
    }
    Ok(cmd)
}

/// Spawn `program` with the given args in `cwd` (see [`claude_command_removing`]).
fn spawn_claude(
    program: &str,
    args: &[String],
    cwd: &str,
    extra_env: &[(String, String)],
    removals: &[String],
    pinned: bool,
) -> anyhow::Result<Child> {
    let resolved = if pinned {
        claude_pinned_program(program)?
    } else {
        claude_program(program)?
    };
    claude_command_resolved(resolved, args, cwd, extra_env, removals)?
        .spawn()
        .map_err(|e| anyhow!("{SPAWN_ERROR_PREFIX}: {e}"))
}

/// Wraps the real `claude` child as a [`SpawnedChild`], reusing `sessions.rs` kill/wait.
/// Providers take ownership of piped stderr.
struct ClaudeSpawnedChild(Mutex<Child>);

impl ClaudeSpawnedChild {
    fn new(child: Child) -> Self {
        Self(Mutex::new(child))
    }
}

impl SpawnedChild for ClaudeSpawnedChild {
    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        lock(&self.0)
            .stderr
            .take()
            .map(|stderr| Box::new(stderr) as Box<dyn Read + Send>)
    }

    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        lock(&self.0)
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>)
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        lock(&self.0)
            .stdin
            .take()
            .map(|s| Box::new(s) as Box<dyn Write + Send>)
    }

    fn id(&self) -> Option<u32> {
        Some(lock(&self.0).id())
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(wait_for_exit(&self.0).unwrap_or(-1))
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(lock(&self.0)
            .try_wait()?
            .map(|status| status.code().unwrap_or(-1)))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        kill_tree(&mut lock(&self.0));
        Ok(())
    }
}

/// The production [`ProcessRunner`] `SessionManager` spawns `claude` sessions through.
/// `output` delegates to [`OsProcessRunner`]; `spawn` is the sole caller of [`spawn_claude`].
pub struct ClaudeProcessRunner;

impl ProcessRunner for ClaudeProcessRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        OsProcessRunner.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        if spec.exact_program {
            return OsProcessRunner.spawn(spec);
        }
        let cwd = spec
            .cwd
            .as_deref()
            .and_then(|p| p.to_str())
            .unwrap_or(DEFAULT_CWD)
            .to_string();
        let extra_env: Vec<(String, String)> = spec
            .envs
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let child = spawn_claude(
            &spec.program,
            &spec.args,
            &cwd,
            &extra_env,
            &spec.env_remove,
            spec.pinned_program,
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;
        Ok(Box::new(ClaudeSpawnedChild::new(child)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_runner_tests.rs"]
mod claude_runner_tests;

//! The production [`aidp_core::process_runner::ProcessRunner`] of agent sessions: it spawns the
//! command each runner builds for its own program.
//! Providers consume child stderr without forwarding confidential diagnostics.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use aidp_core::process_runner::{OsProcessRunner, ProcessRunner, ProcessSpec, SpawnedChild};

use crate::models::runner_registration::CommandBuilder;
use crate::provider_registry::RunnerRegistry;
use crate::sync::lock;

const SPAWN_ERROR_PREFIX: &str = "cannot start";

/// How long the stdout reader sleeps between two exit polls of its child.
const CHILD_EXIT_POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

/// Kill the whole process tree: on Windows a `.cmd` shim spawns `node`, hence `taskkill /T`.
pub(crate) fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(crate::models::constants::process::CREATE_NO_WINDOW)
            .status();
    }
    let _ = child.kill();
}

/// Wait for `child` to exit without holding its mutex, so `cancel` and `shutdown` can kill it.
/// `None` when the status is unreadable or has no code.
pub(crate) fn wait_for_exit(child: &Mutex<Child>) -> Option<i32> {
    loop {
        let polled = lock(child).try_wait();
        match polled {
            Ok(Some(status)) => return status.code(),
            Ok(None) => std::thread::sleep(CHILD_EXIT_POLL_INTERVAL),
            Err(_) => return None,
        }
    }
}

/// `program` with the arguments, working directory and environment of `spec`, and piped stdio.
pub(crate) fn piped_command(program: impl AsRef<std::ffi::OsStr>, spec: &ProcessSpec) -> Command {
    let mut command = Command::new(program);
    command.args(&spec.args).envs(&spec.envs);
    if let Some(cwd) = &spec.cwd {
        command.current_dir(cwd);
    }
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(crate::models::constants::process::CREATE_NO_WINDOW);
    }
    command
}

/// Wraps a real child as a [`SpawnedChild`]; providers take ownership of piped stderr.
struct ProcessChild(Mutex<Child>);

impl ProcessChild {
    fn new(child: Child) -> Self {
        Self(Mutex::new(child))
    }
}

impl SpawnedChild for ProcessChild {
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

/// The production [`ProcessRunner`] `SessionManager` spawns agent sessions through.
/// `output` delegates to [`OsProcessRunner`]; `spawn` asks the runner that owns the program of
/// the spec for its command, and runs any other program as configured.
pub struct AgentProcessRunner {
    builders: BTreeMap<String, CommandBuilder>,
}

impl AgentProcessRunner {
    /// A runner that builds the commands of the programs `registry` knows.
    pub fn new(registry: &RunnerRegistry) -> Self {
        Self {
            builders: registry.command_builders(),
        }
    }
}

impl ProcessRunner for AgentProcessRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        OsProcessRunner.output(spec)
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let mut command = match self.builders.get(&spec.program) {
            Some(build) => build(spec)?,
            None => piped_command(aidp_core::program::configured_now(&spec.program), spec),
        };
        let child = command.spawn().map_err(|error| {
            std::io::Error::other(format!("{SPAWN_ERROR_PREFIX} {}: {error}", spec.program))
        })?;
        Ok(Box::new(ProcessChild::new(child)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/agent_process_runner_tests.rs"]
mod tests;

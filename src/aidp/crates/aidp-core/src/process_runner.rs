//! The one substitutable point of contact with child processes:
//! [`OsProcessRunner`] spawns them, [`ScriptedProcessRunner`] replays canned
//! output for tests.

use std::io::{BufRead, BufReader, Read, Write};
use std::ops::ControlFlow;
use std::process::{Child, Command, Output, Stdio};
use std::sync::Mutex;
use std::thread;

use crate::bounded_process::finish_whole;
use crate::models::constants::process::LAUNCH_IN_TEST_REFUSED;
use crate::models::constants::process_tree::CHILD_EXIT_POLL_INTERVAL;
use crate::models::port::SharedPort;
use aidp_state::models::constants::paths::CARGO_MANIFEST_DIR_ENV;
use aidp_state::paths::is_cargo_test_binary;
use aidp_util::sync::lock;

pub use crate::models::process::ProcessSpec;
#[cfg(any(test, feature = "testing"))]
pub use crate::models::process::ScriptedOutput;

/// A live or already-finished child process, abstracted just enough that a
/// fake can hand back an in-memory stdout stream.
pub trait SpawnedChild: Send {
    /// Take the child's stdout reader, if one was requested and not already
    /// taken.
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>>;

    /// Take the child's stdin writer, if one was requested and not already
    /// taken.
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>>;

    /// Take stderr when the runner exposes a captured error stream.
    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }

    /// The child's process id, where one exists.
    fn id(&self) -> Option<u32>;

    /// Block until the child exits, returning its exit status as an integer
    /// code (platform-dependent on signal termination).
    fn wait(&mut self) -> std::io::Result<i32>;

    /// Return the exit code if the child has already exited, without blocking.
    fn try_wait(&mut self) -> std::io::Result<Option<i32>>;

    /// Terminate the child immediately.
    fn kill(&mut self) -> std::io::Result<()>;

    /// Stops an owned process tree; fake or custom children default to their own kill operation.
    fn kill_tree(&mut self) -> std::io::Result<()> {
        self.kill()
    }
}

/// A source of child processes.
pub trait ProcessRunner: SharedPort {
    /// Run `spec` to completion, capturing its whole output, like [`std::process::Command::output`]
    /// but within `spec.timeout`.
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output>;

    /// Start `spec` without waiting for it, returning a handle to interact
    /// with it while it runs.
    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>>;
}

fn build_command(spec: &ProcessSpec) -> Command {
    let mut cmd = Command::new(crate::program::configured_now(&spec.program));
    if spec.owned_process_group {
        own_process_group(&mut cmd);
    }
    cmd.args(&spec.args);
    if let Some(cwd) = &spec.cwd {
        cmd.current_dir(cwd);
    }
    for (k, v) in &spec.envs {
        cmd.env(k, v);
    }
    for name in &spec.env_remove {
        cmd.env_remove(name);
    }
    cmd
}

/// Without a console window; a child that captures its output has nothing to show in one.
fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(aidp_util::programs::CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

fn own_process_group(command: &mut Command) {
    hide_window(command);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
}

/// Starts `command` as is, without a window, so that `kill_tree` stops its descendants too.
pub fn spawn_owned(command: &mut Command) -> std::io::Result<Box<dyn SpawnedChild>> {
    refuse_in_tests(command.get_program())?;
    own_process_group(command);
    Ok(Box::new(OsSpawnedChild {
        child: command.spawn()?,
        owned_process_group: true,
    }))
}

struct OsSpawnedChild {
    child: std::process::Child,
    owned_process_group: bool,
}

impl SpawnedChild for OsSpawnedChild {
    fn take_stderr(&mut self) -> Option<Box<dyn Read + Send>> {
        self.child
            .stderr
            .take()
            .map(|stream| Box::new(stream) as Box<dyn Read + Send>)
    }
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>)
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        self.child
            .stdin
            .take()
            .map(|s| Box::new(s) as Box<dyn Write + Send>)
    }

    fn id(&self) -> Option<u32> {
        Some(self.child.id())
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(self.child.wait()?.code().unwrap_or(-1))
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(self
            .child
            .try_wait()?
            .map(|status| status.code().unwrap_or(-1)))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        self.child.kill()
    }

    fn kill_tree(&mut self) -> std::io::Result<()> {
        if !self.owned_process_group {
            return self.child.kill();
        }
        terminate_owned_tree(self.child.id())?;
        if self.child.try_wait()?.is_none() {
            if let Err(error) = self.child.kill() {
                if self.child.try_wait()?.is_none() {
                    return Err(error);
                }
            }
        }
        Ok(())
    }
}

/// The real runner: every method spawns via [`std::process::Command`].
pub struct OsProcessRunner;

impl ProcessRunner for OsProcessRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        refuse_gh_when_offline(spec)?;
        refuse_in_tests(spec.program.as_ref())?;
        let mut command = build_command(spec);
        hide_window(&mut command);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = OsSpawnedChild {
            child: command.spawn()?,
            owned_process_group: cfg!(windows) || spec.owned_process_group,
        };
        let finished = finish_whole(&mut child, spec)?;
        Ok(Output {
            status: child.child.wait()?,
            stdout: finished.stdout,
            stderr: finished.stderr,
        })
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        refuse_gh_when_offline(spec)?;
        refuse_in_tests(spec.program.as_ref())?;
        let mut cmd = build_command(spec);
        cmd.stdin(stdio_for(spec.piped_stdin));
        cmd.stdout(stdio_for(spec.piped_stdout));
        cmd.stderr(stdio_for(spec.piped_stderr));
        if spec.detached {
            detach(&mut cmd, spec.owned_process_group);
        }
        let child = cmd.spawn()?;
        Ok(Box::new(OsSpawnedChild {
            child,
            owned_process_group: spec.owned_process_group,
        }))
    }
}

/// `hidden` keeps the windowless console of an owned group: PowerShell needs one.
fn detach(command: &mut Command, hidden: bool) {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    if !hidden {
        std::os::windows::process::CommandExt::creation_flags(
            command,
            crate::models::constants::process_tree::DETACHED_PROCESS_FLAGS,
        );
    }
    #[cfg(not(windows))]
    let _ = hidden;
}

/// Refuses to start a program from a cargo test binary: a test mocks the port instead.
pub fn refuse_in_tests(program: &std::ffi::OsStr) -> std::io::Result<()> {
    let run_by_cargo = std::env::var_os(CARGO_MANIFEST_DIR_ENV).is_some();
    let in_test = std::env::current_exe().is_ok_and(|exe| is_cargo_test_binary(&exe, run_by_cargo));
    if in_test {
        return Err(std::io::Error::other(format!(
            "{LAUNCH_IN_TEST_REFUSED}: {}",
            program.to_string_lossy()
        )));
    }
    Ok(())
}

pub(crate) fn refuse_gh_when_offline(spec: &ProcessSpec) -> std::io::Result<()> {
    let reaches_network = crate::offline::is_gh_program(&spec.program)
        || crate::offline::is_network_git(&spec.program, &spec.args);
    if reaches_network && crate::offline::is_offline() {
        return Err(crate::offline::refusal());
    }
    Ok(())
}

fn stdio_for(piped: bool) -> Stdio {
    if piped {
        Stdio::piped()
    } else {
        Stdio::inherit()
    }
}

fn terminate_owned_tree(process_id: u32) -> std::io::Result<()> {
    use crate::models::constants::process_tree::*;
    #[cfg(windows)]
    {
        use crate::models::constants::settings_programs::PROGRAM_POWERSHELL;
        use aidp_util::programs::CREATE_NO_WINDOW;
        use std::os::windows::process::CommandExt;
        let status = Command::new(TASKKILL)
            .args(TASKKILL_FLAGS)
            .arg(process_id.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if status.success() {
            return Ok(());
        }
        let status = Command::new(crate::program::configured_now(PROGRAM_POWERSHELL))
            .args(POWERSHELL_FLAGS)
            .arg(format!("{WINDOWS_DESCENDANTS}{process_id}"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if status.success() {
            return Ok(());
        }
    }
    #[cfg(unix)]
    {
        let pid = i32::try_from(process_id)
            .ok()
            .and_then(rustix::process::Pid::from_raw)
            .ok_or_else(|| std::io::Error::other(TREE_UNCONFIRMED))?;
        match rustix::process::kill_process_group(pid, rustix::process::Signal::KILL) {
            Ok(()) | Err(rustix::io::Errno::SRCH) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
    #[cfg(windows)]
    return Err(std::io::Error::other(format!(
        "{TREE_UNCONFIRMED}: {process_id}"
    )));
}

#[cfg(any(test, feature = "testing"))]
struct ScriptedChild {
    stdout: Option<std::io::Cursor<Vec<u8>>>,
    status_code: i32,
}

#[cfg(any(test, feature = "testing"))]
impl SpawnedChild for ScriptedChild {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        self.stdout
            .take()
            .map(|c| Box::new(c) as Box<dyn Read + Send>)
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }

    fn id(&self) -> Option<u32> {
        None
    }

    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(self.status_code)
    }

    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok(Some(self.status_code))
    }

    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(any(test, feature = "testing"))]
/// A fake [`ProcessRunner`] replaying canned output instead of spawning real
/// processes. Public so other crates' tests can use it too.
#[derive(Default)]
pub struct ScriptedProcessRunner {
    pub scripted_output: Mutex<ScriptedOutput>,
    pub spawn_stdout: Mutex<Vec<u8>>,
}

#[cfg(any(test, feature = "testing"))]
impl ScriptedProcessRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// What [`ProcessRunner::output`] returns for every call.
    pub fn with_output(self, out: ScriptedOutput) -> Self {
        *lock(&self.scripted_output) = out;
        self
    }

    /// What a spawned child's stdout reader yields.
    pub fn with_spawn_stdout(self, bytes: Vec<u8>) -> Self {
        *lock(&self.spawn_stdout) = bytes;
        self
    }
}

#[cfg(any(test, feature = "testing"))]
impl ProcessRunner for ScriptedProcessRunner {
    fn output(&self, _spec: &ProcessSpec) -> std::io::Result<Output> {
        let scripted = lock(&self.scripted_output);
        #[cfg(unix)]
        let status = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(scripted.status_code)
        };
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(scripted.status_code as u32)
        };
        Ok(Output {
            status,
            stdout: scripted.stdout.clone(),
            stderr: scripted.stderr.clone(),
        })
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        let stdout = lock(&self.spawn_stdout).clone();
        let status_code = lock(&self.scripted_output).status_code;
        Ok(Box::new(ScriptedChild {
            stdout: Some(std::io::Cursor::new(stdout)),
            status_code,
        }))
    }
}

/// Kill the whole process tree: a `.cmd` shim spawns `node` on Windows; on Unix the child must
/// lead its own group.
pub fn kill_tree(child: &mut Child) {
    let _ = terminate_owned_tree(child.id());
    let _ = child.kill();
}

/// Hands each line of `stream` to `on_line`, end stripped and invalid UTF-8 replaced,
/// until the stream ends or fails, or `on_line` breaks.
pub fn for_each_line(stream: impl Read, mut on_line: impl FnMut(&str) -> ControlFlow<()>) {
    let mut reader = BufReader::new(stream);
    let mut bytes = Vec::new();
    while reader
        .read_until(b'\n', &mut bytes)
        .is_ok_and(|read| read > 0)
    {
        if bytes.ends_with(b"\n") {
            bytes.pop();
            if bytes.ends_with(b"\r") {
                bytes.pop();
            }
        }
        if on_line(&String::from_utf8_lossy(&bytes)).is_break() {
            break;
        }
        bytes.clear();
    }
}

/// Waits for the child in `slot` to exit, holding its mutex only for each poll so a cancel can still
/// kill it. `None` when the slot is empty or `try_wait` fails.
pub fn wait_for_child(slot: &Mutex<Option<Box<dyn SpawnedChild>>>) -> Option<i32> {
    loop {
        let polled = {
            let mut guard = lock(slot);
            let running = guard.as_mut()?;
            let polled = running.try_wait();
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

/// Wait for `child` to exit without holding its mutex, so `cancel` and `shutdown` can kill it.
/// `None` when the status is unreadable or has no code.
pub fn wait_for_exit(child: &Mutex<Child>) -> Option<i32> {
    loop {
        let polled = lock(child).try_wait();
        match polled {
            Ok(Some(status)) => return status.code(),
            Ok(None) => thread::sleep(CHILD_EXIT_POLL_INTERVAL),
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/process_runner_tests.rs"]
mod tests;

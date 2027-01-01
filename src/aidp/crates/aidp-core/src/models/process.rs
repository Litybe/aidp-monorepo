//! Plain data describing processes for [`crate::process_runner::ProcessRunner`].

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use crate::models::constants::process::DEFAULT_PROCESS_TIMEOUT;

/// A process to run, as plain data; the runner decides how to execute it.
#[derive(Debug, Clone)]
pub struct ProcessSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub envs: BTreeMap<String, String>,
    /// Variables removed from the child environment after `envs` is applied.
    pub env_remove: Vec<String>,
    pub piped_stdin: bool,
    pub piped_stdout: bool,
    pub piped_stderr: bool,
    pub owned_process_group: bool,
    /// `program` is a resolved executable: a runner with its own program lookup runs it as given.
    pub exact_program: bool,
    /// The entry names this program itself: a runner's override variable does not replace it.
    pub pinned_program: bool,
    /// Spawned to outlive this process: no stdio, and no console unless `owned_process_group` hides one.
    pub detached: bool,
    /// Longest `output` waits before it stops the tree; `None` waits for ever. `spawn` ignores it.
    pub timeout: Option<Duration>,
}

impl Default for ProcessSpec {
    fn default() -> Self {
        Self {
            program: String::new(),
            args: Vec::new(),
            cwd: None,
            envs: BTreeMap::new(),
            env_remove: Vec::new(),
            piped_stdin: false,
            piped_stdout: false,
            piped_stderr: false,
            owned_process_group: false,
            exact_program: false,
            pinned_program: false,
            detached: false,
            timeout: Some(DEFAULT_PROCESS_TIMEOUT),
        }
    }
}

impl ProcessSpec {
    /// `program` with no arguments, no piped stdio, inherited cwd and env.
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            ..Self::default()
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn cwd(mut self, cwd: impl Into<PathBuf>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }
}

/// The program, arguments, directory and environment of `command`; stdio is left to the caller.
impl From<&Command> for ProcessSpec {
    fn from(command: &Command) -> Self {
        let text = |value: &OsStr| value.to_string_lossy().into_owned();
        let mut spec =
            ProcessSpec::new(text(command.get_program())).args(command.get_args().map(text));
        spec.cwd = command.get_current_dir().map(PathBuf::from);
        for (name, value) in command.get_envs() {
            match value {
                Some(value) => {
                    spec.envs.insert(text(name), text(value));
                }
                None => spec.env_remove.push(text(name)),
            }
        }
        spec
    }
}

#[cfg(any(test, feature = "testing"))]
/// A canned reply a scripted runner hands back for one call.
#[derive(Debug, Clone, Default)]
pub struct ScriptedOutput {
    pub status_code: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

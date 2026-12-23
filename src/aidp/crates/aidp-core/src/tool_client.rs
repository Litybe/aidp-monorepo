//! Calls to `git` and `gh` through the [`ProcessRunner`] port: one way to report a failure.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

use crate::models::constants::settings_programs::{PROGRAM_GH, PROGRAM_GIT};
use crate::process_runner::{ProcessRunner, ProcessSpec};

/// Why a command gave no output.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("{command}: {source}")]
    NotStarted {
        command: String,
        source: std::io::Error,
    },
    #[error("{command} failed: {stderr}")]
    Failed { command: String, stderr: String },
}

impl ToolError {
    /// The error text alone: stderr, or why the program did not start.
    pub fn detail(&self) -> String {
        match self {
            ToolError::NotStarted { source, .. } => source.to_string(),
            ToolError::Failed { stderr, .. } => stderr.clone(),
        }
    }
}

fn command_text(spec: &ProcessSpec) -> String {
    format!("{} {}", spec.program, spec.args.join(" "))
}

fn started(runner: &dyn ProcessRunner, spec: &ProcessSpec) -> Result<Output, ToolError> {
    runner.output(spec).map_err(|source| ToolError::NotStarted {
        command: command_text(spec),
        source,
    })
}

/// The raw stdout of `spec`, which must exit 0.
pub fn checked(runner: &dyn ProcessRunner, spec: &ProcessSpec) -> Result<Vec<u8>, ToolError> {
    let output = started(runner, spec)?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(ToolError::Failed {
        command: command_text(spec),
        stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
    })
}

/// One tool, bound to a runner and a directory.
pub struct ToolClient<'a> {
    runner: &'a dyn ProcessRunner,
    program: &'static str,
    cwd: Option<PathBuf>,
    envs: BTreeMap<String, String>,
}

impl<'a> ToolClient<'a> {
    pub fn git(runner: &'a dyn ProcessRunner, cwd: &Path) -> Self {
        Self {
            runner,
            program: PROGRAM_GIT,
            cwd: Some(cwd.to_path_buf()),
            envs: BTreeMap::new(),
        }
    }

    /// `gh` in the current directory of the process; [`ToolClient::within`] picks another.
    pub fn gh(runner: &'a dyn ProcessRunner) -> Self {
        Self {
            runner,
            program: PROGRAM_GH,
            cwd: None,
            envs: BTreeMap::new(),
        }
    }

    pub fn within(mut self, cwd: &Path) -> Self {
        self.cwd = Some(cwd.to_path_buf());
        self
    }

    pub fn env(mut self, name: &str, value: &str) -> Self {
        self.envs.insert(name.to_string(), value.to_string());
        self
    }

    fn spec<S: AsRef<str>>(&self, args: &[S]) -> ProcessSpec {
        ProcessSpec {
            cwd: self.cwd.clone(),
            envs: self.envs.clone(),
            ..ProcessSpec::new(self.program).args(args.iter().map(AsRef::as_ref))
        }
    }

    /// The complete result, whatever the exit code.
    pub fn output<S: AsRef<str>>(&self, args: &[S]) -> Result<Output, ToolError> {
        started(self.runner, &self.spec(args))
    }

    pub fn bytes<S: AsRef<str>>(&self, args: &[S]) -> Result<Vec<u8>, ToolError> {
        checked(self.runner, &self.spec(args))
    }

    /// Stdout as written: a porcelain status line may start with a significant space.
    pub fn raw<S: AsRef<str>>(&self, args: &[S]) -> Result<String, ToolError> {
        self.bytes(args)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Stdout without surrounding white space.
    pub fn text<S: AsRef<str>>(&self, args: &[S]) -> Result<String, ToolError> {
        self.raw(args).map(|text| text.trim().to_string())
    }

    /// Stdout without its trailing white space; `None` on any failure or when nothing is left.
    pub fn optional<S: AsRef<str>>(&self, args: &[S]) -> Option<String> {
        let text = self.raw(args).ok()?;
        let kept = text.trim_end();
        (!kept.is_empty()).then(|| kept.to_string())
    }

    /// Whether the command starts and exits 0.
    pub fn succeeds<S: AsRef<str>>(&self, args: &[S]) -> bool {
        self.bytes(args).is_ok()
    }
}

#[cfg(test)]
#[path = "../tests/unit/tool_client_tests.rs"]
mod tests;

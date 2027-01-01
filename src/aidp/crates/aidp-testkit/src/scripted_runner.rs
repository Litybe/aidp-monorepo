use std::process::{ExitStatus, Output};
use std::sync::{Arc, Mutex, MutexGuard};

use aidp_core::models::process::{ProcessSpec, ScriptedOutput};
use aidp_core::process_runner::{ProcessRunner, SpawnedChild};
use aidp_util::sync::lock;

use crate::models::scripted_replies::ScriptedReplies;
use crate::recording_writer::RecordingWriter;
use crate::scripted_child::ScriptedChild;

const INPUT_FLAG: &str = "--input";
const UNSCRIPTED_CALL: &str = "unscripted call";
const UNSCRIPTED_SPAWN: &str = "spawn is not scripted";

type Responder = Arc<dyn Fn(&ProcessSpec) -> std::io::Result<ScriptedOutput> + Send + Sync>;

/// A fake [`ProcessRunner`]: rules, queued replies or a closure answer `output`, and every spec is
/// recorded. Clones share the rules and the record; `spawn` fails unless [`Self::spawning`].
#[derive(Clone, Default)]
pub struct ScriptedRunner {
    replies: Arc<Mutex<ScriptedReplies>>,
    responder: Option<Responder>,
    spawn_stdout: Option<Vec<u8>>,
    exit_code: i32,
    refuses_output: bool,
    pub stdin: RecordingWriter,
}

impl ScriptedRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// The first rule whose `needle` is in the space-joined arguments answers.
    pub fn rule(self, needle: &str, exit_code: i32, stdout: &str) -> Self {
        self.add(needle, exit_code, stdout, "");
        self
    }

    /// Exit code 1 and `stderr` for the arguments holding `needle`.
    pub fn fail(self, needle: &str, stderr: &str) -> Self {
        self.add(needle, 1, "", stderr);
        self
    }

    /// Adds a rule to a runner already handed out.
    pub fn add(&self, needle: &str, exit_code: i32, stdout: &str, stderr: &str) {
        let reply = ScriptedOutput {
            status_code: exit_code,
            stdout: stdout.into(),
            stderr: stderr.into(),
        };
        self.state().rules.push((needle.to_string(), reply));
    }

    /// Exit code 1 for a call no rule or queued reply answers.
    pub fn strict(self) -> Self {
        self.state().strict = true;
        self
    }

    /// What a call no rule or queued reply answers prints, with exit code 0.
    pub fn with_default_stdout(self, stdout: &str) -> Self {
        self.set_default_stdout(stdout);
        self
    }

    pub fn set_default_stdout(&self, stdout: &str) {
        self.state().default_stdout = stdout.into();
    }

    /// Successful replies handed out one per unmatched call, in order.
    pub fn replies<I>(self, replies: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<Vec<u8>>,
    {
        self.state()
            .queued
            .extend(replies.into_iter().map(Into::into));
        self
    }

    /// Answers every `output` call with `responder`, in place of the rules.
    pub fn answering<F>(mut self, responder: F) -> Self
    where
        F: Fn(&ProcessSpec) -> std::io::Result<ScriptedOutput> + Send + Sync + 'static,
    {
        self.responder = Some(Arc::new(responder));
        self
    }

    /// `spawn` hands out a [`ScriptedChild`] printing `stdout`.
    pub fn spawning(mut self, stdout: &str) -> Self {
        self.spawn_stdout = Some(stdout.into());
        self
    }

    /// Stands in for a spawned CLI alone: `output` fails and records nothing.
    pub fn spawn_only(stdout: &str) -> Self {
        Self {
            refuses_output: true,
            ..Self::new().spawning(stdout)
        }
    }

    /// Every child it spawns exits with `code`.
    pub fn exiting(mut self, code: i32) -> Self {
        self.exit_code = code;
        self
    }

    /// A shared handle for the code under test.
    pub fn runner(&self) -> Arc<dyn ProcessRunner> {
        Arc::new(self.clone())
    }

    /// Every spec run or spawned, in call order.
    pub fn specs(&self) -> Vec<ProcessSpec> {
        self.state().specs.clone()
    }

    /// The arguments of every call.
    pub fn argvs(&self) -> Vec<Vec<String>> {
        self.state()
            .specs
            .iter()
            .map(|spec| spec.args.clone())
            .collect()
    }

    /// The arguments of every call, joined by spaces.
    pub fn calls(&self) -> Vec<String> {
        self.state()
            .specs
            .iter()
            .map(|spec| spec.args.join(" "))
            .collect()
    }

    /// The content of every file passed after `--input`.
    pub fn inputs(&self) -> Vec<String> {
        self.state().inputs.clone()
    }

    /// Everything the spawned children received on stdin.
    pub fn written(&self) -> String {
        let bytes = lock(&self.stdin.0).clone();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn state(&self) -> MutexGuard<'_, ScriptedReplies> {
        lock(&self.replies)
    }

    fn record(&self, spec: &ProcessSpec) {
        let input = spec
            .args
            .iter()
            .position(|arg| arg == INPUT_FLAG)
            .and_then(|position| spec.args.get(position + 1))
            .and_then(|path| std::fs::read_to_string(path).ok());
        let mut state = self.state();
        state.specs.push(spec.clone());
        state.inputs.extend(input);
    }

    fn scripted(&self, spec: &ProcessSpec) -> ScriptedOutput {
        let line = spec.args.join(" ");
        let mut state = self.state();
        if let Some((_, reply)) = state
            .rules
            .iter()
            .find(|(needle, _)| line.contains(needle.as_str()))
        {
            return reply.clone();
        }
        if let Some(stdout) = state.queued.pop_front() {
            return ScriptedOutput {
                stdout,
                ..ScriptedOutput::default()
            };
        }
        if state.strict {
            return ScriptedOutput {
                status_code: 1,
                stderr: UNSCRIPTED_CALL.into(),
                ..ScriptedOutput::default()
            };
        }
        ScriptedOutput {
            stdout: state.default_stdout.clone(),
            ..ScriptedOutput::default()
        }
    }
}

impl ProcessRunner for ScriptedRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<Output> {
        if self.refuses_output {
            return Err(std::io::Error::other(UNSCRIPTED_CALL));
        }
        self.record(spec);
        let reply = match &self.responder {
            Some(responder) => responder(spec)?,
            None => self.scripted(spec),
        };
        Ok(Output {
            status: exit_status(reply.status_code),
            stdout: reply.stdout,
            stderr: reply.stderr,
        })
    }

    fn spawn(&self, spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        self.record(spec);
        let stdout = self
            .spawn_stdout
            .clone()
            .ok_or_else(|| std::io::Error::other(UNSCRIPTED_SPAWN))?;
        Ok(Box::new(ScriptedChild {
            stdout,
            stdin: self.stdin.clone(),
            exit_code: self.exit_code,
        }))
    }
}

/// A process status whose `code()` is `code` on both families.
fn exit_status(code: i32) -> ExitStatus {
    #[cfg(unix)]
    {
        std::os::unix::process::ExitStatusExt::from_raw(code << 8)
    }
    #[cfg(windows)]
    {
        std::os::windows::process::ExitStatusExt::from_raw(code as u32)
    }
}

#[cfg(test)]
#[path = "../tests/unit/scripted_runner_tests.rs"]
mod tests;

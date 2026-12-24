//! Shared in-process `gh` mock implementing `ProcessRunner` for `aidp gh` tests.

use aidp_core::models::process::{ProcessSpec, ScriptedOutput};
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner, SpawnedChild};
use std::sync::{Arc, Mutex};

struct Rule {
    needle: String,
    exit_code: i32,
    stdout: String,
    stderr: String,
}

struct State {
    rules: Vec<Rule>,
    default_stdout: String,
    calls: Vec<String>,
    argvs: Vec<Vec<String>>,
    inputs: Vec<String>,
    strict: bool,
}

/// A scripted, thread-safe fake `gh` backed by `ProcessRunner`.
/// The first rule whose needle matches the joined argv answers.
#[derive(Clone)]
pub struct FakeGh {
    state: Arc<Mutex<State>>,
}

impl Default for FakeGh {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeGh {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                rules: Vec::new(),
                default_stdout: String::new(),
                calls: Vec::new(),
                argvs: Vec::new(),
                inputs: Vec::new(),
                strict: false,
            })),
        }
    }

    /// Returns `stdout` with exit code 0 when no rule matches.
    pub fn with_default_stdout(self, stdout: impl Into<String>) -> Self {
        self.state.lock().expect("fake gh lock").default_stdout = stdout.into();
        self
    }

    /// Fails with exit code 1 when an unscripted call arrives.
    pub fn strict(self) -> Self {
        self.state.lock().expect("fake gh lock").strict = true;
        self
    }

    /// Adds a rule returning `stdout` and `exit_code` when `joined_args.contains(needle)`.
    pub fn rule(&self, needle: &str, exit_code: i32, stdout: &str) -> &Self {
        self.scripted(needle, exit_code, stdout, "")
    }

    /// Adds a rule returning exit code 1 and `stderr`.
    pub fn fail(&self, needle: &str, stderr: &str) -> &Self {
        self.scripted(needle, 1, "", stderr)
    }

    /// Adds a rule with explicit exit code, stdout, and stderr.
    pub fn scripted(&self, needle: &str, exit_code: i32, stdout: &str, stderr: &str) -> &Self {
        self.state.lock().expect("fake gh lock").rules.push(Rule {
            needle: needle.to_string(),
            exit_code,
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        });
        self
    }

    /// Shared runner handle for [`aidp_cli::EmbeddedPorts::runner`].
    pub fn runner(&self) -> Arc<dyn ProcessRunner> {
        Arc::new(self.clone())
    }

    /// Recorded invocations, each joined by spaces.
    pub fn calls(&self) -> Vec<String> {
        self.state.lock().expect("fake gh lock").calls.clone()
    }

    /// Recorded argv vectors in call order.
    pub fn argvs(&self) -> Vec<Vec<String>> {
        self.state.lock().expect("fake gh lock").argvs.clone()
    }

    /// Flattened contents of every file passed after `--input`.
    pub fn inputs(&self) -> Vec<String> {
        self.state.lock().expect("fake gh lock").inputs.clone()
    }
}

impl ProcessRunner for FakeGh {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        let joined = spec.args.join(" ");
        let input_body = spec
            .args
            .iter()
            .position(|arg| arg == "--input")
            .and_then(|pos| spec.args.get(pos + 1))
            .and_then(|path| std::fs::read_to_string(path).ok());
        let (status_code, stdout, stderr) = {
            let mut state = self.state.lock().expect("fake gh lock");
            state.calls.push(joined.clone());
            state.argvs.push(spec.args.clone());
            if let Some(body) = input_body {
                state.inputs.push(body);
            }
            if let Some(rule) = state
                .rules
                .iter()
                .find(|rule| !rule.needle.is_empty() && joined.contains(&rule.needle))
            {
                let stderr = if rule.exit_code != 0 {
                    format!("refused {}", rule.stderr)
                } else {
                    rule.stderr.clone()
                };
                (rule.exit_code, rule.stdout.clone(), stderr)
            } else if state.strict {
                (1, String::new(), "unscripted gh call".to_string())
            } else {
                (0, state.default_stdout.clone(), String::new())
            }
        };
        ScriptedProcessRunner::new()
            .with_output(ScriptedOutput {
                status_code,
                stdout: stdout.into_bytes(),
                stderr: stderr.into_bytes(),
            })
            .output(spec)
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other("spawn is not scripted"))
    }
}

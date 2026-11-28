//! Gemini CLI provider: command line and stream-json events over a [`ProcessRunner`].

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use aidp_agents::config::GEMINI_PROGRAM;
use aidp_agents::models::constants::permission_mode;
use aidp_agents::{
    AgentControl, AgentError, AgentEvent, AgentHandle, AgentProvider, AgentSpec, Capabilities,
    ExitReason, GeminiApprovalMode, ProviderRunner, UnenforcedRules,
};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec};
use anyhow::anyhow;

use crate::claude_provider::{exit_reason, wait_for_child, ChildCell};
use crate::gemini_events::tail_chars;
use crate::models::constants::gemini::{
    APPROVAL_MODE_FLAG, DIRECTORY_SEPARATOR, GEMINI_BIN_ENV, INCLUDE_DIRECTORIES_FLAG, LOG_PREFIX,
    MODEL_FLAG, NOT_FOUND_MESSAGE, NO_STDOUT_MESSAGE, OUTPUT_FORMAT_FLAG, PERSONA_SEPARATOR,
    PROMPT_WRITE_LOG_MESSAGE, PUSH_BRANCH_RULE_PREFIX, RESUME_FLAG, RULE_SEPARATOR,
    STDERR_LOG_MESSAGE, STDERR_READ_BYTES, STDERR_TAIL_CHARS, STREAM_JSON, UNENFORCED_REFUSAL_HEAD,
    UNENFORCED_REFUSAL_TAIL, UNENFORCED_WARNING_HEAD, UNSUPPORTED_POLICY_MESSAGE,
};
use crate::models::constants::session_profile::ASK_USER_QUESTION_TOOL;
use crate::models::exit_signal::ExitSignal;
use crate::models::gemini_control::GeminiControl;
use crate::models::gemini_translator::GeminiTranslator;
pub use crate::models::GeminiProvider;
use crate::models::{ProviderBuild, RunnerRegistration};
use crate::sync::lock;

/// The `gemini` executable: `AIDP_GEMINI_BIN` when set, else the first match on `PATH`.
pub fn resolve_gemini_program() -> anyhow::Result<PathBuf> {
    match std::env::var(GEMINI_BIN_ENV)
        .ok()
        .filter(|value| !value.is_empty())
    {
        Some(binary) => {
            let path = PathBuf::from(&binary);
            if !path.is_absolute() || !path.is_file() {
                anyhow::bail!("{GEMINI_BIN_ENV}={binary} is not an absolute path to a file");
            }
            Ok(path)
        }
        None => aidp_integrations::resolve_program(GEMINI_PROGRAM)
            .ok_or_else(|| anyhow!(NOT_FOUND_MESSAGE)),
    }
}

/// The command that runs a `gemini` process description built by this provider.
fn gemini_process_command(spec: &ProcessSpec) -> std::io::Result<Command> {
    let executable = resolve_gemini_program().map_err(std::io::Error::other)?;
    Ok(crate::agent_process_runner::piped_command(executable, spec))
}

/// The command of a `gemini` task run outside the daemon; a custom `program` is used as given.
pub fn gemini_command(
    program: &str,
    args: &[String],
    cwd: &std::path::Path,
    environment: &[(String, String)],
) -> anyhow::Result<Command> {
    let executable = if program == GEMINI_PROGRAM {
        resolve_gemini_program()?
    } else {
        PathBuf::from(program)
    };
    let mut command = Command::new(executable);
    command
        .args(args)
        .current_dir(cwd)
        .envs(environment.iter().cloned());
    command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(crate::models::constants::process::CREATE_NO_WINDOW);
    }
    Ok(command)
}

fn refuse_unsupported_policy(spec: &AgentSpec) -> Result<(), AgentError> {
    let unsupported = spec.mcp_configuration.is_some()
        || spec.strict_mcp_config == Some(true)
        || spec
            .mcp_servers
            .as_ref()
            .is_some_and(|servers| !servers.is_empty())
        || !spec.denied_shell_commands.is_empty()
        || !spec.denied_mcp_tools.is_empty();
    if unsupported {
        return Err(AgentError::Config(UNSUPPORTED_POLICY_MESSAGE.to_string()));
    }
    Ok(())
}

/// The restrictions of `spec` that no flag of the Gemini CLI enforces, one line each.
/// `AskUserQuestion` is not listed: a Gemini session has no host to relay a question.
pub(crate) fn unenforced_restrictions(spec: &AgentSpec) -> Vec<String> {
    let mut rules: Vec<String> = spec
        .denied_tools
        .iter()
        .filter(|rule| rule.as_str() != ASK_USER_QUESTION_TOOL)
        .cloned()
        .collect();
    if let Some(branch) = &spec.push_branch {
        rules.push(format!("{PUSH_BRANCH_RULE_PREFIX}{branch}"));
    }
    rules
}

/// The `gemini` argv of `spec`, followed by the entry's own fixed arguments.
pub(crate) fn gemini_args(spec: &AgentSpec, fixed_args: &[String]) -> Vec<String> {
    let approval = GeminiApprovalMode::for_permission_mode(
        spec.permission_mode
            .as_deref()
            .unwrap_or(permission_mode::DEFAULT),
    );
    let mut args = vec![
        OUTPUT_FORMAT_FLAG.to_string(),
        STREAM_JSON.to_string(),
        APPROVAL_MODE_FLAG.to_string(),
        approval.as_str().to_string(),
    ];
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        args.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(resume) = spec.session_id.as_deref().filter(|id| !id.is_empty()) {
        args.extend([RESUME_FLAG.to_string(), resume.to_string()]);
    }
    if !spec.add_dirs.is_empty() {
        let directories: Vec<String> = spec
            .add_dirs
            .iter()
            .map(|directory| directory.to_string_lossy().to_string())
            .collect();
        args.extend([
            INCLUDE_DIRECTORIES_FLAG.to_string(),
            directories.join(DIRECTORY_SEPARATOR),
        ]);
    }
    args.extend(fixed_args.iter().cloned());
    args
}

/// The stdin text: the persona, when there is one, then the prompt.
pub(crate) fn gemini_prompt(spec: &AgentSpec) -> String {
    match spec
        .persona
        .as_deref()
        .filter(|persona| !persona.trim().is_empty())
    {
        Some(persona) => format!("{persona}{PERSONA_SEPARATOR}{}", spec.prompt),
        None => spec.prompt.clone(),
    }
}

impl AgentControl for GeminiControl {
    fn cancel(&self) -> Result<(), AgentError> {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(child) = lock(&self.child).as_mut() {
            child.kill()?;
        }
        Ok(())
    }

    fn reply_permission(&self, _id: &str, _allow: bool) -> Result<(), AgentError> {
        Err(AgentError::UnsupportedControl)
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(self.exit.wait())
    }
}

/// Keeps the end of the child's stderr, draining it so the child never blocks on it.
fn collect_stderr(mut stderr: Box<dyn Read + Send>) -> JoinHandle<String> {
    thread::spawn(move || {
        let mut tail = String::new();
        let mut chunk = vec![0u8; STDERR_READ_BYTES];
        loop {
            match stderr.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    tail.push_str(&String::from_utf8_lossy(&chunk[..count]));
                    tail = tail_chars(&tail, STDERR_TAIL_CHARS);
                }
            }
        }
        tracing::debug!(stderr = %tail, "{STDERR_LOG_MESSAGE}");
        tail
    })
}

/// Reads stdout to its end, then reports the exit; send failures mean the consumer left.
fn pump(
    stdout: Box<dyn Read + Send>,
    events: Sender<AgentEvent>,
    child: ChildCell,
    cancelled: Arc<AtomicBool>,
    exit: Arc<ExitSignal>,
    stderr: Option<JoinHandle<String>>,
) {
    let mut translator = GeminiTranslator::default();
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        for event in translator.translate(trimmed) {
            let _ = events.send(event);
        }
    }
    let code = wait_for_child(&child);
    let was_cancelled = cancelled.load(Ordering::SeqCst);
    let stderr_tail = stderr
        .and_then(|collector| collector.join().ok())
        .unwrap_or_default();
    for event in translator.finish(code, was_cancelled, &stderr_tail) {
        let _ = events.send(event);
    }
    let reason = exit_reason(code, was_cancelled);
    exit.set(reason);
    let _ = events.send(AgentEvent::Exited { code, reason });
}

impl GeminiProvider {
    /// A provider of the configured `id` running `program` with the entry's `fixed_args`.
    pub fn new(
        runner: Arc<dyn ProcessRunner>,
        id: &str,
        program: &str,
        fixed_args: Vec<String>,
        unenforced_rules: UnenforcedRules,
    ) -> Self {
        Self {
            runner,
            id: id.to_string(),
            program: program.to_string(),
            fixed_args,
            unenforced_rules,
        }
    }

    fn from_build(build: &ProviderBuild) -> Self {
        let program = build
            .entry
            .program
            .clone()
            .unwrap_or_else(|| ProviderRunner::Gemini.default_program().to_string());
        Self::new(
            build.runner.clone(),
            &build.id,
            &program,
            build.entry.args.clone(),
            build.entry.unenforced_rules,
        )
    }

    /// How the registry builds Gemini providers: from the entry that declares the runner.
    pub fn registration() -> RunnerRegistration {
        RunnerRegistration {
            runner: ProviderRunner::Gemini,
            default_id: None,
            program: GEMINI_PROGRAM,
            factory: Arc::new(|build| Arc::new(Self::from_build(build))),
            command: Arc::new(gemini_process_command),
        }
    }

    /// The warning line of the restrictions a permitted launch runs without; refuses them otherwise.
    fn unenforced_warning(&self, spec: &AgentSpec) -> Result<Option<String>, AgentError> {
        let rules = unenforced_restrictions(spec);
        if rules.is_empty() {
            return Ok(None);
        }
        let listed = rules.join(RULE_SEPARATOR);
        match self.unenforced_rules {
            UnenforcedRules::Refuse => Err(AgentError::Config(format!(
                "{UNENFORCED_REFUSAL_HEAD}{listed}{UNENFORCED_REFUSAL_TAIL}"
            ))),
            UnenforcedRules::Allow => Ok(Some(format!("{UNENFORCED_WARNING_HEAD}{listed}"))),
        }
    }
}

impl AgentProvider for GeminiProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            native_skills: false,
            hooks: false,
            permission_host: false,
            structured_output: true,
            resume: true,
            cost_reporting: false,
            live_input: false,
        }
    }

    /// Starts one headless run with the prompt on stdin, closed once written.
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        refuse_unsupported_policy(&spec)?;
        let warning = self.unenforced_warning(&spec)?;
        let mut process =
            ProcessSpec::new(&self.program).args(gemini_args(&spec, &self.fixed_args));
        process.cwd = Some(spec.work_dir.clone());
        process.piped_stdin = true;
        process.piped_stdout = true;
        process.piped_stderr = true;
        process.envs = spec.env.clone();
        let mut child = self.runner.spawn(&process)?;
        let stderr = child.take_stderr().map(collect_stderr);
        let stdout = child
            .take_stdout()
            .ok_or_else(|| AgentError::Spawn(NO_STDOUT_MESSAGE.to_string()))?;
        let stdin = child.take_stdin();
        let child_cell: ChildCell = Arc::new(Mutex::new(Some(child)));
        let cancelled = Arc::new(AtomicBool::new(false));
        let exit = Arc::new(ExitSignal::new());
        let (sender, receiver) = mpsc::channel();
        if let Some(warning) = warning {
            tracing::warn!("{warning}");
            let _ = sender.send(AgentEvent::Log {
                text: format!("{LOG_PREFIX} {warning}"),
            });
        }
        let (pump_child, pump_cancelled, pump_exit) =
            (child_cell.clone(), cancelled.clone(), exit.clone());
        thread::spawn(move || {
            pump(
                stdout,
                sender,
                pump_child,
                pump_cancelled,
                pump_exit,
                stderr,
            )
        });
        if let Some(mut stdin) = stdin {
            let written = stdin
                .write_all(gemini_prompt(&spec).as_bytes())
                .and_then(|()| stdin.flush());
            if let Err(error) = written {
                tracing::warn!(%error, "{PROMPT_WRITE_LOG_MESSAGE}");
            }
        }
        let control = GeminiControl {
            child: child_cell,
            cancelled,
            exit,
        };
        Ok(AgentHandle::new(receiver, Box::new(control)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/gemini_provider_tests.rs"]
mod tests;

//! Claude Code provider: command-line construction and stream-json events over a [`ProcessRunner`].

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use aidp_agents::{
    is_safe_session_id, AgentControl, AgentError, AgentEvent, AgentHandle, AgentProvider,
    AgentSpec, Capabilities, ExitReason, PermissionPolicy, ProviderRunner, QuestionAnswer,
    UserMessage,
};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use serde_json::Value;

use crate::claude_events::{claude_line_events, permission_entry};
use crate::claude_input::{answer_line, interrupt_line, message_line};
use crate::launch_policy::validate_policy_spec;
use crate::models::claude_control::ClaudeControl;
use crate::models::constants::flow_execution::SKILL_ROOT_ENV;
use crate::models::constants::host_auth::HOST_AUTH_ENV;
use crate::models::constants::process::{
    ALLOW_API_KEY_ENABLED, ALLOW_API_KEY_ENV, ANTHROPIC_API_KEY_ENV, ANTHROPIC_AUTH_TOKEN_ENV,
    CLAUDE_AUTH_STATUS_ARGS, CLAUDE_BIN_ENV, CLAUDE_NOT_FOUND_MESSAGE, DEFAULT_CWD,
};
use crate::models::enums::{
    ControlSubtype, MessageRole, PermissionBehavior, SessionProfile, StreamMessageType,
};
use crate::models::exit_signal::ExitSignal;
pub use crate::models::ClaudeCodeProvider;
use crate::models::{
    ControlResponseBody, ControlResponseLine, PermissionDecision, ReplyContent, UserMessageBody,
    UserStreamMessage,
};
use crate::models::{ProviderBuild, RunnerRegistration};
use crate::sync::lock;

/// Provider id of the Claude Code CLI.
pub const CLAUDE_PROVIDER_ID: &str = "claude";
pub(crate) const CLAUDE_PROGRAM: &str = "claude";
pub(crate) const BASE_CLAUDE_ARGS: &[&str] = &[
    "-p",
    "--output-format",
    "stream-json",
    "--input-format",
    "stream-json",
    "--verbose",
    "--permission-mode",
];
const MODEL_FLAG: &str = "--model";
const EFFORT_FLAG: &str = "--effort";
const MAX_BUDGET_FLAG: &str = "--max-budget-usd";
const RESUME_FLAG: &str = "--resume";
const PERSONA_FLAG: &str = "--append-system-prompt";
const NO_STDOUT_MESSAGE: &str = "no stdout";
const INVALID_SESSION_ID_MESSAGE: &str =
    "cannot resume: stored claude session id is not a valid identifier";
const INITIAL_PROMPT_FAILED: &str = "Failed to send initial prompt: ";
const INPUT_CLOSED_MESSAGE: &str = "session input closed";
const CHILD_EXIT_POLL_INTERVAL: Duration = Duration::from_millis(100);
const DENY_MESSAGE: &str = "denied by the gateway";

pub(crate) type ChildCell = Arc<Mutex<Option<Box<dyn SpawnedChild>>>>;
pub(crate) type StdinCell = Arc<Mutex<Option<Box<dyn Write + Send>>>>;
pub(crate) type PermissionCell = Arc<Mutex<BTreeMap<String, Value>>>;

/// The persona of a session, followed by the denial guidance when the session is headless.
fn headless_persona(persona: Option<&str>, headless: bool) -> Option<String> {
    if !headless {
        return persona.map(str::to_string);
    }
    let guidance = crate::models::constants::launch_policy::HEADLESS_DENIAL_GUIDANCE;
    Some(match persona {
        Some(persona) => format!(
            "{persona}

{guidance}"
        ),
        None => guidance.to_string(),
    })
}

/// The deny rules the host adds to a launch: shell prefixes (and the headless verbs), then MCP tools.
fn host_deny_rules(spec: &AgentSpec, headless: bool) -> Vec<String> {
    let headless_denied: &[&str] = if headless {
        crate::models::constants::launch_policy::HEADLESS_DENIED_COMMANDS
    } else {
        &[]
    };
    let mut deny_rules = Vec::new();
    for command in spec
        .denied_shell_commands
        .iter()
        .map(String::as_str)
        .chain(headless_denied.iter().copied())
    {
        deny_rules.extend([
            format!("Bash({command}:*)"),
            format!("Bash(rtk {command}:*)"),
        ]);
    }
    for (server, tools) in &spec.denied_mcp_tools {
        deny_rules.extend(tools.iter().map(|tool| format!("mcp__{server}__{tool}")));
    }
    deny_rules
}

/// The permission mode, then model, effort, budget and resume flags of `spec`.
fn claude_launch_options(spec: &AgentSpec) -> Vec<String> {
    let mode = spec
        .permission_mode
        .as_deref()
        .unwrap_or(aidp_agents::models::constants::permission_mode::DEFAULT);
    let mut options = vec![mode.to_string()];
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        options.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(effort) = spec.effort.as_deref().filter(|effort| !effort.is_empty()) {
        options.extend([EFFORT_FLAG.to_string(), effort.to_string()]);
    }
    if let Some(budget) = spec.budget_usd.filter(|budget| *budget > 0.0) {
        options.extend([MAX_BUDGET_FLAG.to_string(), budget.to_string()]);
    }
    if let Some(resume) = spec.session_id.as_deref() {
        options.extend([RESUME_FLAG.to_string(), resume.to_string()]);
    }
    options
}

/// The `claude` argv of `spec`, with no MCP configuration and no prompt relay.
fn restricted_claude_args(spec: &AgentSpec) -> Result<Vec<String>, AgentError> {
    use crate::models::constants::session_profile::{
        ADD_DIR_FLAG, ALLOWED_TOOLS_FLAG, DISALLOWED_TOOLS_FLAG, PUSH_BRANCH_DENY_RULES,
    };
    validate_policy_spec(spec)?;
    let headless = spec.permission_policy == PermissionPolicy::Headless;
    let persona = headless_persona(spec.persona.as_deref(), headless);
    let push_allow_rules = spec
        .push_branch
        .as_deref()
        .map(SessionProfile::push_branch_allow_rules)
        .transpose()
        .map_err(|error| AgentError::Config(error.to_string()))?;
    let host_rules = host_deny_rules(spec, headless);
    let mut args: Vec<String> = BASE_CLAUDE_ARGS.iter().map(|arg| arg.to_string()).collect();
    args.extend(claude_launch_options(spec));
    let denies_in_tail = !spec.denied_tools.is_empty() || push_allow_rules.is_some();
    if denies_in_tail {
        args.push(DISALLOWED_TOOLS_FLAG.to_string());
        args.extend(spec.denied_tools.iter().cloned());
        if push_allow_rules.is_some() {
            args.extend(PUSH_BRANCH_DENY_RULES.iter().map(|rule| rule.to_string()));
        }
        args.extend(host_rules.iter().cloned());
    }
    if let Some(rules) = push_allow_rules {
        args.push(ALLOWED_TOOLS_FLAG.to_string());
        args.extend(rules);
    }
    if !spec.allowed_tools.is_empty() {
        args.push(ALLOWED_TOOLS_FLAG.to_string());
        args.extend(spec.allowed_tools.iter().cloned());
    }
    if !spec.add_dirs.is_empty() {
        args.push(ADD_DIR_FLAG.to_string());
        args.extend(
            spec.add_dirs
                .iter()
                .map(|directory| directory.to_string_lossy().to_string()),
        );
    }
    if let Some(persona) = persona {
        args.extend([PERSONA_FLAG.to_string(), persona]);
    }
    if spec.strict_mcp_config == Some(true)
        || spec.mcp_servers.is_some()
        || spec.mcp_configuration.is_some()
    {
        args.push(crate::models::constants::launch_policy::STRICT_MCP_FLAG.to_string());
    }
    if !denies_in_tail && !host_rules.is_empty() {
        args.push(DISALLOWED_TOOLS_FLAG.to_string());
        args.extend(host_rules);
    }
    Ok(args)
}

/// The restricted argv of `spec`, relaying permission prompts over stdio only when its policy asks.
fn claude_session_args(spec: &AgentSpec) -> Result<Vec<String>, AgentError> {
    let mut args = restricted_claude_args(spec)?;
    // Without the prompt tool a headless claude does not even offer AskUserQuestion; with it,
    // bypass/dontAsk modes still decide every other tool themselves (no request reaches the host).
    if spec.ask_questions
        || matches!(
            spec.permission_policy,
            PermissionPolicy::Default | PermissionPolicy::Stdio
        )
    {
        args.extend([
            crate::models::constants::claude_permissions::PROMPT_TOOL_FLAG.to_string(),
            crate::models::constants::claude_permissions::STDIO.to_string(),
        ]);
    }
    Ok(args)
}

/// Build the `claude` command without a shell; `AIDP_CLAUDE_BIN` overrides the PATH lookup.
/// Inherited API-key vars are stripped unless `AIDP_ALLOW_API_KEY=1`; a provider's `extra_env` wins.
pub fn claude_command(
    args: &[String],
    cwd: &str,
    extra_env: &[(String, String)],
) -> anyhow::Result<Command> {
    let program = match std::env::var(CLAUDE_BIN_ENV).ok().filter(|v| !v.is_empty()) {
        Some(bin) => {
            if !Path::new(&bin).is_absolute() || !Path::new(&bin).is_file() {
                anyhow::bail!("{CLAUDE_BIN_ENV}={bin} is not an absolute path to a file");
            }
            PathBuf::from(bin)
        }
        None => aidp_integrations::resolve_program(CLAUDE_PROGRAM)
            .ok_or_else(|| anyhow::anyhow!(CLAUDE_NOT_FOUND_MESSAGE))?,
    };
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(root) = crate::paths::skill_root() {
        cmd.env(SKILL_ROOT_ENV, root);
    }
    if std::env::var(ALLOW_API_KEY_ENV).ok().as_deref() != Some(ALLOW_API_KEY_ENABLED) {
        cmd.env_remove(ANTHROPIC_API_KEY_ENV);
        cmd.env_remove(ANTHROPIC_AUTH_TOKEN_ENV);
    }
    for (k, v) in extra_env {
        cmd.env(k, v);
    }
    if extra_env
        .iter()
        .any(|(k, _)| k == ANTHROPIC_API_KEY_ENV || k == ANTHROPIC_AUTH_TOKEN_ENV)
    {
        for host_var in HOST_AUTH_ENV {
            cmd.env_remove(host_var);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::models::constants::process::CREATE_NO_WINDOW);
    }
    Ok(cmd)
}

/// The command that runs a `claude` process description built by this provider.
fn claude_process_command(spec: &ProcessSpec) -> std::io::Result<Command> {
    let cwd = spec
        .cwd
        .as_deref()
        .and_then(Path::to_str)
        .unwrap_or(DEFAULT_CWD);
    let environment: Vec<(String, String)> = spec
        .envs
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    claude_command(&spec.args, cwd, &environment)
        .map_err(|error| std::io::Error::other(error.to_string()))
}

/// The `claude` program to probe: a non-blank `AIDP_CLAUDE_BIN` value, else `claude`.
pub(crate) fn claude_program(configured: Option<&str>) -> String {
    configured
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(CLAUDE_PROGRAM)
        .to_string()
}

/// The process description handed to the runner: piped stdio, workspace cwd, extra environment.
pub(crate) fn claude_process_spec(
    args: Vec<String>,
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> ProcessSpec {
    let mut spec = ProcessSpec::new(CLAUDE_PROGRAM).args(args);
    spec.cwd = Some(cwd.to_path_buf());
    spec.piped_stdin = true;
    spec.piped_stdout = true;
    spec.piped_stderr = true;
    for (key, value) in env {
        spec.envs.insert(key.clone(), value.clone());
    }
    spec
}

/// One stream-json line carrying `prompt` as a user message.
pub(crate) fn user_message_line(prompt: &str) -> String {
    let line = UserStreamMessage {
        message_type: StreamMessageType::User,
        message: UserMessageBody {
            role: MessageRole::User,
            content: ReplyContent::Text(prompt.to_string()),
        },
    };
    serde_json::to_string(&line).unwrap_or_default()
        + "
"
}

/// Wait for the child to exit, holding its mutex only for each poll so a cancel can still kill it.
pub(crate) fn wait_for_child(child: &Mutex<Option<Box<dyn SpawnedChild>>>) -> Option<i32> {
    loop {
        let polled = {
            let mut guard = lock(child);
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

/// The control response line allowing or denying the tool request `id`.
fn permission_response_line(id: &str, allow: bool, input: Value) -> ControlResponseLine {
    let (behavior, message) = if allow {
        (PermissionBehavior::Allow, None)
    } else {
        (PermissionBehavior::Deny, Some(DENY_MESSAGE.to_string()))
    };
    ControlResponseLine {
        message_type: StreamMessageType::ControlResponse,
        response: ControlResponseBody {
            subtype: ControlSubtype::Success,
            request_id: id.to_string(),
            response: PermissionDecision {
                behavior,
                message,
                updated_input: allow.then_some(input),
            },
        },
    }
}

pub(crate) fn exit_reason(code: Option<i32>, cancelled: bool) -> ExitReason {
    if cancelled {
        ExitReason::Cancelled
    } else if code == Some(0) {
        ExitReason::Completed
    } else {
        ExitReason::Failed
    }
}

impl ExitSignal {
    pub(crate) fn new() -> Self {
        Self {
            reason: Mutex::new(None),
            ended: Condvar::new(),
        }
    }

    pub(crate) fn set(&self, reason: ExitReason) {
        *lock(&self.reason) = Some(reason);
        self.ended.notify_all();
    }

    pub(crate) fn wait(&self) -> ExitReason {
        let mut guard = lock(&self.reason);
        loop {
            if let Some(reason) = *guard {
                return reason;
            }
            guard = self
                .ended
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

impl ClaudeControl {
    fn write_input(&self, line: &str) -> Result<(), AgentError> {
        let mut guard = lock(&self.stdin);
        let writer = guard.as_mut().ok_or_else(|| {
            AgentError::Io(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                INPUT_CLOSED_MESSAGE,
            ))
        })?;
        writer.write_all(line.as_bytes())?;
        writer.flush()?;
        Ok(())
    }
}

impl AgentControl for ClaudeControl {
    fn cancel(&self) -> Result<(), AgentError> {
        self.cancelled.store(true, Ordering::SeqCst);
        lock(&self.stdin).take();
        if let Some(child) = lock(&self.child).as_mut() {
            child.kill()?;
        }
        Ok(())
    }

    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError> {
        let mut permissions = lock(&self.permissions);
        let input = permissions.get(id).cloned().ok_or_else(|| {
            AgentError::Config(
                crate::models::constants::claude_permissions::INVALID_REQUEST.to_string(),
            )
        })?;
        let line = serde_json::to_string(&permission_response_line(id, allow, input))
            .map_err(std::io::Error::other)?
            + "
";
        self.write_input(&line)?;
        permissions.remove(id);
        Ok(())
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(self.exit.wait())
    }

    fn send_message(&self, message: &UserMessage) -> Result<(), AgentError> {
        self.write_input(&message_line(message)?)
    }

    fn answer_question(&self, answer: &QuestionAnswer) -> Result<(), AgentError> {
        self.write_input(&answer_line(answer)?)
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        self.write_input(&interrupt_line(&crate::ids::new_id())?)
    }

    fn close_input(&self) -> Result<(), AgentError> {
        lock(&self.stdin).take();
        Ok(())
    }
}

/// Reads stdout to its end, then reports the exit; send failures mean the consumer left.
fn pump(
    stdout: Box<dyn std::io::Read + Send>,
    events: Sender<AgentEvent>,
    child: ChildCell,
    cancelled: Arc<AtomicBool>,
    exit: Arc<ExitSignal>,
    permissions: PermissionCell,
    configuration: Option<Arc<aidp_agents::McpConfiguration>>,
) {
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        for event in claude_line_events(trimmed, configuration.as_deref()) {
            if let Some((id, input)) = permission_entry(&event) {
                lock(&permissions).insert(id, input);
            }
            let _ = events.send(crate::mcp_provider::redact_event(
                configuration.as_deref(),
                event,
            ));
        }
    }
    let code = wait_for_child(&child);
    let reason = exit_reason(code, cancelled.load(Ordering::SeqCst));
    exit.set(reason);
    let _ = events.send(AgentEvent::Exited { code, reason });
}

impl ClaudeCodeProvider {
    /// The built-in provider, id `claude`, on the subscription.
    pub fn new(runner: Arc<dyn ProcessRunner>) -> Self {
        Self {
            runner,
            id: CLAUDE_PROVIDER_ID.to_string(),
            on_subscription: true,
        }
    }

    /// The provider of a configured id: an alias keeps the subscription unless its entry sets an endpoint.
    fn from_build(build: &ProviderBuild) -> Self {
        Self {
            runner: build.runner.clone(),
            id: build.id.clone(),
            on_subscription: !build.entry.overrides_endpoint(),
        }
    }

    /// How the registry builds Claude providers, and the id that needs no entry.
    pub fn registration() -> RunnerRegistration {
        RunnerRegistration {
            runner: ProviderRunner::Claude,
            default_id: Some(CLAUDE_PROVIDER_ID),
            program: CLAUDE_PROGRAM,
            factory: Arc::new(|build| Arc::new(Self::from_build(build))),
            command: Arc::new(claude_process_command),
        }
    }
}

impl AgentProvider for ClaudeCodeProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            native_skills: true,
            hooks: true,
            permission_host: true,
            structured_output: true,
            resume: true,
            cost_reporting: true,
            live_input: true,
        }
    }

    fn validate_session_id(&self, id: &str) -> Result<(), AgentError> {
        if is_safe_session_id(id) {
            Ok(())
        } else {
            Err(AgentError::InvalidSessionId(
                INVALID_SESSION_ID_MESSAGE.to_string(),
            ))
        }
    }

    fn on_subscription(&self) -> bool {
        self.on_subscription
    }

    fn legacy_session_key(&self) -> bool {
        true
    }

    fn login_probe(&self) -> Option<Command> {
        let configured = std::env::var(CLAUDE_BIN_ENV).ok();
        let mut command = Command::new(claude_program(configured.as_deref()));
        command.args(CLAUDE_AUTH_STATUS_ARGS);
        Some(command)
    }

    fn find_external_session(
        &self,
        home: &Path,
        project_path: &str,
        id: &str,
    ) -> Result<String, AgentError> {
        crate::claude_sessions::find(home, project_path, id)
            .map(|found| found.id)
            .map_err(|error| match error {
                crate::session_error::SessionError::NotFound(message) => {
                    AgentError::NotFound(message)
                }
                other => AgentError::Config(other.to_string()),
            })
    }

    /// Starts the session and sends `spec.prompt` as its first user message, keeping stdin open.
    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        let mut args = claude_session_args(&spec)?;
        let mut environment = spec.env.clone();
        if let Some(configuration) = &spec.mcp_configuration {
            let (json, variables) = crate::mcp_provider::claude_configuration(configuration)?;
            args.extend([crate::models::constants::mcp::CONFIG_FLAG.to_string(), json]);
            environment.extend(variables);
        }
        if let Some(configuration) = &spec.additional_mcp_configuration {
            let (json, variables) = crate::mcp_provider::claude_configuration(configuration)?;
            args.extend([crate::models::constants::mcp::CONFIG_FLAG.to_string(), json]);
            environment.extend(variables);
        }
        let process = claude_process_spec(args, &spec.work_dir, &environment);
        let mut child = self.runner.spawn(&process).map_err(|error| {
            if spec.mcp_configuration.is_some() {
                AgentError::Spawn(crate::models::constants::mcp::CONFIGURATION_ERROR.to_string())
            } else {
                AgentError::Io(error)
            }
        })?;
        crate::mcp_provider::drain_stderr(child.as_mut(), spec.mcp_configuration.is_some());
        let stdout = child
            .take_stdout()
            .ok_or_else(|| AgentError::Spawn(NO_STDOUT_MESSAGE.to_string()))?;
        let stdin_cell: StdinCell = Arc::new(Mutex::new(child.take_stdin()));
        let child_cell: ChildCell = Arc::new(Mutex::new(Some(child)));
        let cancelled = Arc::new(AtomicBool::new(false));
        let exit = Arc::new(ExitSignal::new());
        let (sender, receiver) = mpsc::channel();
        let permissions: PermissionCell = Arc::new(Mutex::new(BTreeMap::new()));
        let pump_permissions = permissions.clone();
        let (pump_child, pump_cancelled, pump_exit) =
            (child_cell.clone(), cancelled.clone(), exit.clone());
        let pump_sender = sender.clone();
        let prompt = spec.prompt;
        let configuration = spec.mcp_configuration;
        thread::spawn(move || {
            pump(
                stdout,
                pump_sender,
                pump_child,
                pump_cancelled,
                pump_exit,
                pump_permissions,
                configuration,
            )
        });
        let control = ClaudeControl {
            child: child_cell,
            stdin: stdin_cell,
            cancelled,
            exit,
            permissions,
        };
        if !prompt.is_empty() && lock(&control.stdin).is_some() {
            if let Err(error) = control.write_input(&user_message_line(&prompt)) {
                let _ = sender.send(AgentEvent::InputFailed {
                    message: format!("{INITIAL_PROMPT_FAILED}{error}"),
                });
            }
        }
        Ok(AgentHandle::new(receiver, Box::new(control)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_argv_golden_tests.rs"]
mod claude_argv_golden_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_launch_args_tests.rs"]
mod claude_launch_args_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_permissions_tests.rs"]
mod claude_permissions_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_command_tests.rs"]
mod claude_command_tests;

//! Claude Code provider: command-line construction and stream-json events over a [`ProcessRunner`].

pub(crate) use aidp_agents::config::CLAUDE_PROGRAM;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

use aidp_agents::{
    AgentAnswer, AgentControl, AgentError, AgentEvent, AgentHandle, AgentImage, AgentProvider,
    AgentSpec, Capabilities, CompletionRequest, ExitReason, ExternalSession,
    ExternalSessionSummary, InteractiveCommand, InteractiveRequest, ModelChoice, OwnedSession,
    PermissionMode, PermissionPolicy, ProbeCommand, ProviderEntry, ProviderLayout,
    VoiceSetupReport, VoiceSupport,
};
use aidp_core::process_runner::{ProcessRunner, ProcessSpec, SpawnedChild};
use aidp_core::sync::lock;
use serde_json::Value;

use crate::claude_stream::ClaudeStreamNormalizer;
use crate::models::claude_control::ClaudeControl;
use crate::models::constants::agentic_method::PERSONA_SEPARATOR;
use crate::models::constants::claude_catalog::{CLAUDE_EFFORTS, EFFORT_MODELS, PLAIN_MODELS};
use crate::models::constants::claude_credentials::CLAUDE_CONFIG_DIR_ENV;
use crate::models::constants::claude_quota::QUOTA_MARKERS;
use crate::models::constants::claude_workspace::{
    HOME_AGENTS_DIR, HOME_COMMANDS_DIR, HOME_SETTINGS_FILE, HOME_SKILLS_DIR, HOME_TRANSCRIPTS_DIR,
    LOCAL_SETTINGS_FILE, TRANSCRIPTS_ENV, WORKSPACE_DIR,
};
use crate::models::enums::{
    ContentBlockType, ControlSubtype, MessageRole, PermissionBehavior, StreamMessageType,
    TextBlockType,
};
use crate::models::exit_signal::ExitSignal;
pub use crate::models::ClaudeCodeProvider;
use crate::models::{
    ClaudeQuestionState, ContentBlock, ControlResponseBody, ControlResponseLine, ImageBlock,
    ImageSource, InterruptRequestBody, InterruptRequestLine, PermissionDecision,
    QuestionAnswersInput, ReplyContent, TextBlock, ToolResultBlock, UserMessageBody,
    UserStreamMessage,
};

/// Provider id of the Claude Code CLI.
pub const CLAUDE_PROVIDER_ID: &str = "claude";
pub(crate) const BASE_CLAUDE_ARGS: &[&str] = &[
    "-p",
    "--output-format",
    "stream-json",
    "--input-format",
    "stream-json",
    "--verbose",
    "--permission-mode",
];
const ALLOWED_TOOLS_FLAG: &str = "--allowedTools";
const ADD_DIR_FLAG: &str = "--add-dir";
const MODEL_FLAG: &str = "--model";
const EFFORT_FLAG: &str = "--effort";
const MAX_BUDGET_FLAG: &str = "--max-budget-usd";
const RESUME_FLAG: &str = "--resume";
const FORK_SESSION_FLAG: &str = "--fork-session";
const SESSION_ID_FLAG: &str = "--session-id";

/// When an owned session started, as an RFC 3339 instant.
fn started_iso(row: &OwnedSession) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(row.started_at_ms)
        .unwrap_or_default()
        .to_rfc3339()
}

/// The sessions of an alias in `project_path`: its registry rows, each enriched by the transcript scan when one has the id.
fn alias_sessions(
    owned: &[OwnedSession],
    project_path: &str,
    scanned: &[ExternalSession],
) -> Vec<ExternalSession> {
    owned
        .iter()
        .filter(|row| aidp_agents::path_key::same_path(&row.cwd, project_path))
        .map(|row| {
            scanned
                .iter()
                .find(|found| found.id == row.session_id)
                .cloned()
                .unwrap_or_else(|| ExternalSession {
                    id: row.session_id.clone(),
                    first_prompt: row.title.clone(),
                    modified: started_iso(row),
                })
        })
        .collect()
}

/// Every session of an alias: its registry rows, each enriched by the transcript scan when one has the id.
fn alias_summaries(
    owned: &[OwnedSession],
    scanned: &[ExternalSessionSummary],
) -> Vec<ExternalSessionSummary> {
    owned
        .iter()
        .map(|row| {
            scanned
                .iter()
                .find(|found| found.id == row.session_id)
                .cloned()
                .unwrap_or_else(|| ExternalSessionSummary {
                    id: row.session_id.clone(),
                    cwd: row.cwd.clone(),
                    git_branch: None,
                    first_prompt: row.title.clone(),
                    started: Some(started_iso(row)),
                    modified: started_iso(row),
                    entrypoint: String::new(),
                    cost_usd: None,
                    model: None,
                })
        })
        .collect()
}
const PERSONA_FLAG: &str = "--append-system-prompt";
const NO_STDOUT_MESSAGE: &str = "no stdout";
const INPUT_CLOSED_MESSAGE: &str = "session input closed";
const CHILD_EXIT_POLL_INTERVAL: Duration = Duration::from_millis(100);
const DENY_MESSAGE: &str = "denied by the gateway";
const DISPLAY_NAME: &str = "Claude";
const NO_HOME_MESSAGE: &str = "cannot locate the home directory";
const INVALID_SESSION_ID: &str =
    "cannot resume: stored claude session id is not a valid identifier";
const ANSWERS_HEADING: &str = "User answers:";
const ANSWER_ARROW: &str = "→";
const ANSWER_NOTE_LABEL: &str = "note:";
const NO_ANSWER: &str = "(no answer)";
const LABEL_SEPARATOR: &str = ", ";
const UNKNOWN_QUESTION: &str = "the question is no longer pending";

pub type ChildCell = Arc<Mutex<Option<Box<dyn SpawnedChild>>>>;
pub type StdinCell = Arc<Mutex<Option<Box<dyn Write + Send>>>>;
pub type PermissionCell = Arc<Mutex<BTreeMap<String, Value>>>;
pub type QuestionCell = Arc<Mutex<Vec<ClaudeQuestionState>>>;

pub(crate) fn validate_policy_spec(spec: &AgentSpec) -> Result<(), AgentError> {
    if let Some(branch) = spec
        .allowed_push_branch
        .as_deref()
        .filter(|_| spec.autonomous)
    {
        crate::claude_profile::validate_push_branch(branch)
            .map_err(|error| AgentError::Config(error.to_string()))?;
    }
    if let Some(configuration) = &spec.mcp_configuration {
        configuration.validate()?;
    }
    spec.validate_policy()
}

/// The persona, then the denial guidance when headless.
fn headless_persona(persona: Option<&str>, headless: bool) -> Option<String> {
    let guidance = aidp_agents::models::constants::launch_policy::HEADLESS_DENIAL_GUIDANCE;
    let persona = persona.filter(|persona| !persona.trim().is_empty());
    let parts: Vec<&str> = [persona, headless.then_some(guidance)]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| parts.join(PERSONA_SEPARATOR))
}

fn spec_policy(spec: &AgentSpec) -> PermissionPolicy {
    spec.permission_mode.policy(spec.headless)
}

fn restricted_claude_args(spec: &AgentSpec) -> Result<Vec<String>, AgentError> {
    validate_policy_spec(spec)?;
    let headless = spec_policy(spec) == PermissionPolicy::Headless;
    let persona = headless_persona(spec.persona.as_deref(), headless);
    let mut args = claude_args(&claude_tail(spec)?, persona.as_deref());
    if spec.strict_mcp_config == Some(true)
        || spec.mcp_servers.is_some()
        || spec.mcp_configuration.is_some()
        || spec.mcp_hub.is_some()
    {
        args.push(crate::models::constants::launch_policy::STRICT_MCP_FLAG.to_string());
    }
    let headless_denied: &[&str] = if headless {
        aidp_agents::models::constants::launch_policy::HEADLESS_DENIED_COMMANDS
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
    if !deny_rules.is_empty() {
        let flag = crate::models::constants::claude_profile::DISALLOWED_TOOLS_FLAG;
        if let Some(position) = args.iter().position(|argument| argument == flag) {
            let end = args[position + 1..]
                .iter()
                .position(|argument| argument.starts_with("--"))
                .map_or(args.len(), |offset| position + 1 + offset);
            args.splice(end..end, deny_rules);
        } else {
            args.push(flag.to_string());
            args.extend(deny_rules);
        }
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
            spec_policy(spec),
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

/// The value Claude Code's own `--permission-mode` flag takes for `mode`.
pub(crate) const fn claude_mode_flag(mode: PermissionMode) -> &'static str {
    use crate::models::constants::claude_permissions as flag;
    match mode {
        PermissionMode::Default => flag::MODE_DEFAULT,
        PermissionMode::AcceptEdits => flag::MODE_ACCEPT_EDITS,
        PermissionMode::Plan => flag::MODE_PLAN,
        PermissionMode::Bypass => flag::MODE_BYPASS,
        PermissionMode::DontAsk => flag::MODE_DONT_ASK,
        PermissionMode::Auto => flag::MODE_AUTO,
    }
}

/// The neutral spelling of a mode Claude Code reported, or the raw text when it is unknown.
pub(crate) fn neutral_mode_name(reported: String) -> String {
    PermissionMode::parse(&reported).map_or(reported, |mode| mode.as_wire_str().to_string())
}

/// The argv tail after [`BASE_CLAUDE_ARGS`]: mode, model, effort, budget, resume, autonomous rules,
/// allowed tools (plus a push-branch launch's push rules), extra directories.
pub(crate) fn claude_tail(spec: &AgentSpec) -> Result<Vec<String>, AgentError> {
    let mut tail = vec![claude_mode_flag(spec.permission_mode).to_string()];
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        tail.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(effort) = spec.effort.as_deref().filter(|effort| !effort.is_empty()) {
        tail.extend([EFFORT_FLAG.to_string(), effort.to_string()]);
    }
    if let Some(budget) = spec.max_budget_usd.filter(|budget| *budget > 0.0) {
        tail.extend([MAX_BUDGET_FLAG.to_string(), budget.to_string()]);
    }
    if let Some(resume) = &spec.resume_session_id {
        tail.extend([RESUME_FLAG.to_string(), resume.clone()]);
        if spec.fork_session {
            tail.push(FORK_SESSION_FLAG.to_string());
        }
    }
    if spec.autonomous {
        tail = crate::claude_profile::autonomous_tail(
            tail,
            spec.ask_questions,
            spec.allowed_push_branch.as_deref(),
        )?;
    }
    if !spec.allowed_tools.is_empty() || !spec.additional_allowed_tools.is_empty() {
        tail.push(ALLOWED_TOOLS_FLAG.to_string());
        tail.extend(spec.allowed_tools.iter().cloned());
        tail.extend(spec.additional_allowed_tools.iter().cloned());
        if let Some(branch) = spec
            .allowed_push_branch
            .as_deref()
            .filter(|_| spec.autonomous)
        {
            tail.extend(
                crate::claude_profile::push_branch_allow_rules(branch)
                    .map_err(|error| AgentError::Config(error.to_string()))?,
            );
        }
    }
    if !spec.add_dirs.is_empty() {
        tail.push(ADD_DIR_FLAG.to_string());
        tail.extend(
            spec.add_dirs
                .iter()
                .map(|dir| dir.to_string_lossy().to_string()),
        );
    }
    Ok(tail)
}

/// The full `claude` argv: base flags, the caller's tail, then the persona when one is set.
pub(crate) fn claude_args(tail: &[String], persona: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = BASE_CLAUDE_ARGS.iter().map(|arg| arg.to_string()).collect();
    args.extend(tail.iter().cloned());
    if let Some(persona) = persona {
        args.extend([PERSONA_FLAG.to_string(), persona.to_string()]);
    }
    args
}

/// The process description handed to the runner: piped stdio, workspace cwd, extra environment.
pub(crate) fn claude_process_spec(
    program: &str,
    args: Vec<String>,
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> ProcessSpec {
    let mut spec = ProcessSpec::new(program).args(args);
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

fn exit_reason(code: Option<i32>, cancelled: bool) -> ExitReason {
    if cancelled {
        ExitReason::Cancelled
    } else if code == Some(0) {
        ExitReason::Completed
    } else {
        ExitReason::Failed
    }
}

impl ExitSignal {
    fn new() -> Self {
        Self {
            reason: Mutex::new(None),
            ended: Condvar::new(),
        }
    }

    fn set(&self, reason: ExitReason) {
        *lock(&self.reason) = Some(reason);
        self.ended.notify_all();
    }

    fn wait(&self) -> ExitReason {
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
    fn write(&self, line: &str) -> Result<(), AgentError> {
        let mut guard = lock(&self.stdin);
        let writer = guard.as_mut().ok_or_else(closed_input)?;
        writer.write_all(line.as_bytes())?;
        writer.flush()?;
        Ok(())
    }

    fn write_value(&self, line: Value) -> Result<(), AgentError> {
        self.write(&(line.to_string() + "\n"))
    }
}

fn closed_input() -> AgentError {
    AgentError::Io(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        INPUT_CLOSED_MESSAGE,
    ))
}

fn to_value<T: serde::Serialize>(line: &T) -> Result<Value, AgentError> {
    serde_json::to_value(line).map_err(|error| AgentError::Io(std::io::Error::other(error)))
}

/// The user message content: the bare text, or a text block followed by the image blocks.
fn reply_content(text: &str, images: &[AgentImage]) -> ReplyContent {
    if images.is_empty() {
        return ReplyContent::Text(text.to_string());
    }
    let text_block = (!text.is_empty()).then(|| {
        ContentBlock::Text(TextBlock {
            block_type: TextBlockType::Text,
            text: text.to_string(),
        })
    });
    let image_blocks = images.iter().map(|image| {
        ContentBlock::Image(ImageBlock {
            block_type: crate::models::enums::ImageBlockType::Image,
            source: ImageSource {
                source_type: crate::models::enums::ImageSourceType::Base64,
                media_type: image.media_type.clone(),
                data: image.data_base64.clone(),
            },
        })
    });
    ReplyContent::Blocks(text_block.into_iter().chain(image_blocks).collect())
}

fn user_line(content: ReplyContent) -> UserStreamMessage {
    UserStreamMessage {
        message_type: StreamMessageType::User,
        message: UserMessageBody {
            role: MessageRole::User,
            content,
        },
    }
}

fn answer_for(answers: &[AgentAnswer], index: usize) -> Option<&AgentAnswer> {
    answers.iter().find(|answer| answer.index == index)
}

fn question_texts(questions: &Value) -> Vec<&str> {
    questions
        .as_array()
        .map(|questions| {
            questions
                .iter()
                .map(|question| question["question"].as_str().unwrap_or(""))
                .collect()
        })
        .unwrap_or_default()
}

/// The `answers` of an allow response: one string per answered question, notes in parentheses.
fn control_answers(questions: &Value, answers: &[AgentAnswer]) -> BTreeMap<String, String> {
    question_texts(questions)
        .into_iter()
        .enumerate()
        .filter_map(|(index, question)| {
            let answer = answer_for(answers, index)?;
            let text = answer.labels.join(LABEL_SEPARATOR);
            let text = match &answer.note {
                Some(note) => format!("{text} ({note})"),
                None => text,
            };
            Some((question.to_string(), text))
        })
        .collect()
}

/// The tool result text of a question answered without a control request.
fn fallback_text(questions: &Value, answers: &[AgentAnswer]) -> String {
    let lines: Vec<String> = question_texts(questions)
        .into_iter()
        .enumerate()
        .map(|(index, question)| match answer_for(answers, index) {
            Some(answer) => format!(
                "- {question}\n  {ANSWER_ARROW} {}{}",
                answer.labels.join(LABEL_SEPARATOR),
                answer
                    .note
                    .as_ref()
                    .map(|note| format!("\n  {ANSWER_NOTE_LABEL} {note}"))
                    .unwrap_or_default()
            ),
            None => format!("- {question}\n  {NO_ANSWER}"),
        })
        .collect();
    format!("{ANSWERS_HEADING}\n{}", lines.join("\n"))
}

impl AgentControl for ClaudeControl {
    fn cancel(&self) -> Result<(), AgentError> {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut stdin) = self.stdin.try_lock() {
            stdin.take();
        }
        let killed = match lock(&self.child).as_mut() {
            Some(child) => child.kill(),
            None => Ok(()),
        };
        lock(&self.stdin).take();
        Ok(killed?)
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
            + "\n";
        self.write(&line)?;
        permissions.remove(id);
        Ok(())
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(self.exit.wait())
    }

    fn send_message(&self, text: &str, images: &[AgentImage]) -> Result<(), AgentError> {
        let message = user_line(reply_content(text, images));
        self.write_value(to_value(&message)?)
    }

    fn send_prompt(&self, text: &str) -> Result<(), AgentError> {
        if lock(&self.stdin).is_none() {
            return Ok(());
        }
        self.write(&user_message_line(text))
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let request = InterruptRequestLine {
            message_type: StreamMessageType::ControlRequest,
            request_id: uuid::Uuid::new_v4().to_string(),
            request: InterruptRequestBody {
                subtype: ControlSubtype::Interrupt,
            },
        };
        self.write_value(to_value(&request)?)
    }

    fn answer_question(&self, id: &str, answers: &[AgentAnswer]) -> Result<(), AgentError> {
        let state = lock(&self.questions)
            .iter()
            .find(|state| state.id == id)
            .cloned()
            .ok_or_else(|| AgentError::Config(UNKNOWN_QUESTION.to_string()))?;
        let line = match &state.control_request_id {
            Some(request_id) => {
                let input = QuestionAnswersInput {
                    questions: state.questions.clone(),
                    answers: control_answers(&state.questions, answers),
                };
                to_value(&ControlResponseLine {
                    message_type: StreamMessageType::ControlResponse,
                    response: ControlResponseBody {
                        subtype: ControlSubtype::Success,
                        request_id: request_id.clone(),
                        response: PermissionDecision {
                            behavior: PermissionBehavior::Allow,
                            message: None,
                            updated_input: Some(to_value(&input)?),
                        },
                    },
                })?
            }
            None => to_value(&user_line(ReplyContent::Blocks(vec![
                ContentBlock::ToolResult(ToolResultBlock {
                    block_type: ContentBlockType::ToolResult,
                    tool_use_id: state.id.clone(),
                    content: fallback_text(&state.questions, answers),
                }),
            ])))?,
        };
        self.write_value(line)?;
        lock(&self.questions).retain(|pending| pending.id != id);
        Ok(())
    }

    fn close_input(&self) -> Result<(), AgentError> {
        let mut stdin = self
            .stdin
            .try_lock()
            .map_err(|_| std::io::Error::from(std::io::ErrorKind::WouldBlock))?;
        stdin.take();
        Ok(())
    }
}

/// Reads stdout to its end, then reports the exit; send failures mean the consumer left.
fn pump(
    stdout: Box<dyn std::io::Read + Send>,
    events: Sender<AgentEvent>,
    control: ClaudeControl,
    secrets: Vec<String>,
) {
    let ClaudeControl {
        child,
        cancelled,
        exit,
        permissions,
        questions,
        ..
    } = control;
    let mut normalizer = ClaudeStreamNormalizer::with_questions(questions.clone());
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        for event in normalizer.events_for_line(trimmed) {
            if let AgentEvent::PermissionRequest { id, input, .. } = &event {
                lock(&permissions).insert(id.clone(), input.clone());
            }
            let _ = events.send(aidp_agents::redact::redact_event(&secrets, event));
        }
    }
    lock(&questions).clear();
    let code = wait_for_child(&child);
    let reason = exit_reason(code, cancelled.load(Ordering::SeqCst));
    exit.set(reason);
    let _ = events.send(AgentEvent::Exited { code, reason });
}

impl ClaudeCodeProvider {
    pub fn new(runner: Arc<dyn ProcessRunner>) -> Self {
        Self {
            runner,
            id: CLAUDE_PROVIDER_ID.to_string(),
            program: CLAUDE_PROGRAM.to_string(),
            args: Vec::new(),
            alias: None,
        }
    }

    /// The provider of the alias `id`: it reports that id and launches with the entry's environment.
    pub fn with_alias(mut self, id: &str, entry: &ProviderEntry) -> Self {
        self.id = id.to_string();
        self.alias = Some(entry.clone());
        self
    }

    /// The environment of the entry for this launch: `env` plus the `env_from` variables read now.
    fn provider_env(&self) -> Result<BTreeMap<String, String>, AgentError> {
        match &self.alias {
            Some(entry) => entry.resolved_env(&self.id, |name| std::env::var(name).ok()),
            None => Ok(BTreeMap::new()),
        }
    }

    /// Where this provider's CLI keeps its transcripts: the entry's `CLAUDE_CONFIG_DIR`, else `~/.claude`.
    fn config_dir(&self) -> Option<std::path::PathBuf> {
        let named = |name: &str| name.eq_ignore_ascii_case(CLAUDE_CONFIG_DIR_ENV);
        self.alias
            .as_ref()
            .and_then(|entry| {
                entry
                    .env_from
                    .iter()
                    .find(|(name, _)| named(name))
                    .and_then(|(_, source)| std::env::var(source).ok())
                    .or_else(|| {
                        let found = entry.env.iter().find(|(name, _)| named(name));
                        found.map(|(_, value)| value.clone())
                    })
            })
            .filter(|folder| !folder.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| aidp_util::paths::home_dir().map(|home| home.join(WORKSPACE_DIR)))
    }

    /// True for an alias whose entry names its own `program`: `AIDP_CLAUDE_BIN` does not replace it.
    fn pinned_program(&self) -> bool {
        self.alias
            .as_ref()
            .is_some_and(|entry| entry.program.is_some())
    }

    fn own_endpoint(&self) -> bool {
        self.alias
            .as_ref()
            .is_some_and(|entry| crate::claude_credentials::overrides_endpoint(entry.env_names()))
    }

    /// The provider running `program` (default `claude`) with `args` before its own flags.
    pub fn with_entry(mut self, program: Option<String>, args: Vec<String>) -> Self {
        if let Some(program) = program {
            self.program = program;
        }
        self.args = args;
        self
    }
}

impl AgentProvider for ClaudeCodeProvider {
    fn id(&self) -> &str {
        &self.id
    }

    fn display_name(&self) -> String {
        match &self.alias {
            Some(_) => self.id.clone(),
            None => DISPLAY_NAME.to_string(),
        }
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            native_skills: true,
            hooks: true,
            permission_host: true,
            structured_output: true,
            resume: true,
            cost_reporting: true,
            fork: true,
            images: true,
        }
    }

    /// The built-in models on the login, none on an alias's own endpoint, then the entry's models.
    fn models(&self) -> Vec<ModelChoice> {
        let built_in = if self.own_endpoint() {
            Vec::new()
        } else {
            EFFORT_MODELS
                .iter()
                .map(|model| ModelChoice::new(model, &CLAUDE_EFFORTS))
                .chain(
                    PLAIN_MODELS
                        .iter()
                        .map(|model| ModelChoice::new(model, &[])),
                )
                .collect()
        };
        let entry = self.alias.clone().unwrap_or_default();
        aidp_agents::entry_catalog(&entry, built_in, |model| ModelChoice::new(model, &[]))
    }

    fn on_subscription(&self) -> bool {
        !self.own_endpoint()
    }

    fn own_subscription(&self) -> bool {
        self.on_subscription()
            && self.alias.as_ref().is_some_and(|entry| {
                entry
                    .env_names()
                    .any(|name| name.eq_ignore_ascii_case(CLAUDE_CONFIG_DIR_ENV))
            })
    }

    fn quota_markers(&self) -> &'static [&'static str] {
        QUOTA_MARKERS
    }

    fn cost_usd(
        &self,
        model: Option<&str>,
        usage: &aidp_agents::TokenUsage,
        reported: Option<f64>,
    ) -> Option<f64> {
        let endpoint_entry = self.alias.as_ref().filter(|_| self.own_endpoint());
        crate::claude_cost::session_cost(endpoint_entry, model, usage, reported)
    }

    fn reserved_env(&self, name: &str) -> bool {
        crate::claude_credentials::is_reserved(name)
    }

    fn validate_spec(&self, spec: &AgentSpec) -> Result<(), AgentError> {
        self.provider_env()?;
        validate_policy_spec(spec)
    }

    fn validate_session_id(&self, session_id: &str) -> Result<(), AgentError> {
        if aidp_agents::identifier::is_safe_identifier(session_id) {
            return Ok(());
        }
        Err(AgentError::Config(INVALID_SESSION_ID.to_string()))
    }

    fn find_session(&self, project_path: &str, session_id: &str) -> Result<String, AgentError> {
        let folder = self
            .config_dir()
            .ok_or_else(|| AgentError::Config(NO_HOME_MESSAGE.to_string()))?;
        crate::claude_sessions::find(&folder, project_path, session_id).map(|found| found.id)
    }

    fn session_history(
        &self,
        cwd: &str,
        session_id: &str,
    ) -> Result<Vec<serde_json::Value>, AgentError> {
        let folder = self
            .config_dir()
            .ok_or_else(|| AgentError::Config(NO_HOME_MESSAGE.to_string()))?;
        crate::claude_history::history(&folder, cwd, session_id)
    }

    fn list_external_sessions(
        &self,
        project_path: &str,
        owned: &[OwnedSession],
    ) -> Vec<ExternalSession> {
        if self.alias.is_some() && owned.is_empty() {
            return Vec::new();
        }
        let scanned = self
            .config_dir()
            .map(|folder| crate::claude_sessions::list(&folder, project_path))
            .unwrap_or_default();
        if self.alias.is_none() {
            return scanned;
        }
        alias_sessions(owned, project_path, &scanned)
    }

    fn list_all_external_sessions(&self, owned: &[OwnedSession]) -> Vec<ExternalSessionSummary> {
        if self.alias.is_some() && owned.is_empty() {
            return Vec::new();
        }
        let scanned = self
            .config_dir()
            .map(|folder| crate::claude_sessions::list_all(&folder))
            .unwrap_or_default();
        if self.alias.is_none() {
            return scanned;
        }
        alias_summaries(owned, &scanned)
    }

    fn interactive_command(
        &self,
        request: &InteractiveRequest,
    ) -> Result<InteractiveCommand, AgentError> {
        let mut args = self.args.clone();
        let given = request.session_id.clone().filter(|id| !id.is_empty());
        let session_id = match given {
            Some(id) => {
                self.validate_session_id(&id)?;
                Some(id)
            }
            None if !request.resume => Some(uuid::Uuid::new_v4().to_string()),
            None => None,
        };
        if let Some(id) = &session_id {
            let flag = if request.resume {
                RESUME_FLAG
            } else {
                SESSION_ID_FLAG
            };
            args.extend([flag.to_string(), id.clone()]);
        }
        let model = request.model.as_deref().filter(|model| !model.is_empty());
        if let Some(model) = model {
            args.extend([MODEL_FLAG.to_string(), model.to_string()]);
        }
        if let Some(effort) =
            aidp_agents::accepted_effort(&self.models(), model, request.effort.as_deref())
        {
            args.extend([EFFORT_FLAG.to_string(), effort.to_string()]);
        }
        args.extend(request.extra_args.iter().cloned());
        let program = self
            .executable()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|_| self.program.clone());
        let env = self.provider_env()?;
        let env_remove = crate::claude_credentials::removals(&env, self.own_endpoint());
        Ok(InteractiveCommand {
            program,
            args,
            env,
            env_remove,
            session_id,
        })
    }

    fn executable(&self) -> Result<std::path::PathBuf, AgentError> {
        let program = if self.pinned_program() {
            crate::claude_runner::claude_pinned_program(&self.program)
        } else {
            crate::claude_runner::claude_program(&self.program)
        };
        program.map_err(|error| AgentError::Spawn(error.to_string()))
    }

    /// Claude Code dictation is unavailable on an alias's own endpoint (it needs the login, not `ANTHROPIC_AUTH_TOKEN`).
    fn voice(&self) -> Option<VoiceSupport> {
        if self.own_endpoint() {
            return None;
        }
        let ready =
            aidp_util::paths::home_dir().is_some_and(|home| crate::claude_voice::is_ready(&home));
        Some(VoiceSupport {
            key: crate::claude_voice::VOICE_KEY.to_string(),
            setup_needed: !ready,
        })
    }

    fn setup_voice(&self) -> Result<VoiceSetupReport, AgentError> {
        if self.own_endpoint() {
            return Err(AgentError::UnsupportedControl);
        }
        let home = aidp_util::paths::home_dir()
            .ok_or_else(|| AgentError::Config(NO_HOME_MESSAGE.to_string()))?;
        crate::claude_voice::setup(&home)
    }

    fn login_probe_command(&self) -> Option<ProbeCommand> {
        if self.own_endpoint() {
            return None;
        }
        Some(crate::claude_login::login_probe_command(&self.program))
    }

    fn remote_control_command(&self, name: &str, work_dir: &str) -> Result<Command, AgentError> {
        crate::claude_remote::remote_control_command(&self.program, name, work_dir)
    }

    fn remote_control_url(&self, line: &str) -> Option<String> {
        crate::claude_remote::extract_url(line)
    }

    fn workspace_files(&self) -> Vec<String> {
        vec![LOCAL_SETTINGS_FILE.to_string()]
    }

    fn workspace_dir(&self) -> Option<String> {
        Some(WORKSPACE_DIR.to_string())
    }

    fn layout(&self) -> ProviderLayout {
        let own = |path: &str| Some(path.to_string());
        ProviderLayout {
            agents_dir: own(HOME_AGENTS_DIR),
            commands_dir: own(HOME_COMMANDS_DIR),
            skills_dir: own(HOME_SKILLS_DIR),
            settings_file: own(HOME_SETTINGS_FILE),
            transcripts_dir: own(HOME_TRANSCRIPTS_DIR),
            transcripts_env: own(TRANSCRIPTS_ENV),
        }
    }

    fn complete(&self, request: &CompletionRequest) -> Result<String, AgentError> {
        let provider_env = self.provider_env()?;
        let removals = crate::claude_credentials::removals(&provider_env, self.own_endpoint());
        let mut request = request.clone();
        request
            .env
            .retain(|(name, _)| !crate::claude_credentials::is_reserved(name));
        request.env.extend(provider_env);
        crate::claude_oneshot::complete(&self.program, &request, &removals)
    }

    fn start(&self, spec: AgentSpec) -> Result<AgentHandle, AgentError> {
        let mut args = self.args.clone();
        args.extend(claude_session_args(&spec)?);
        let provider_env = self.provider_env()?;
        let mut secrets = aidp_agents::redact::secret_values(&provider_env);
        aidp_agents::redact::add_mcp_secrets(
            &mut secrets,
            [
                &spec.mcp_configuration,
                &spec.additional_mcp_configuration,
                &spec.mcp_hub,
            ]
            .map(|configuration| configuration.as_deref()),
        );
        let mut environment = spec.env.clone();
        environment.retain(|name, _| !crate::claude_credentials::is_reserved(name));
        environment.extend(provider_env.clone());
        let configurations = [
            &spec.mcp_configuration,
            &spec.additional_mcp_configuration,
            &spec.mcp_hub,
        ];
        let mut mcp_values = 0;
        for configuration in configurations.into_iter().flatten() {
            let (json, variables) =
                crate::mcp_provider::claude_configuration(configuration, mcp_values)?;
            mcp_values += variables.len();
            args.extend([crate::models::constants::mcp::CONFIG_FLAG.to_string(), json]);
            environment.extend(variables);
        }
        let mut process = claude_process_spec(&self.program, args, &spec.work_dir, &environment);
        process.env_remove =
            crate::claude_credentials::removals(&provider_env, self.own_endpoint());
        for name in &spec.env_remove {
            if !environment.contains_key(name) && !process.env_remove.contains(name) {
                process.env_remove.push(name.clone());
            }
        }
        process.pinned_program = self.pinned_program();
        let mut child = self.runner.spawn(&process).map_err(|error| {
            if spec.mcp_configuration.is_some() {
                AgentError::Spawn(crate::models::constants::mcp::CONFIGURATION_ERROR.to_string())
            } else {
                AgentError::Io(error)
            }
        })?;
        crate::mcp_provider::drain_stderr(
            child.as_mut(),
            spec.mcp_configuration.is_some(),
            secrets.clone(),
        );
        let stdout = child
            .take_stdout()
            .ok_or_else(|| AgentError::Spawn(NO_STDOUT_MESSAGE.to_string()))?;
        let stdin_cell: StdinCell = Arc::new(Mutex::new(child.take_stdin()));
        let child_cell: ChildCell = Arc::new(Mutex::new(Some(child)));
        let cancelled = Arc::new(AtomicBool::new(false));
        let exit = Arc::new(ExitSignal::new());
        let (sender, receiver) = mpsc::channel();
        let permissions: PermissionCell = Arc::new(Mutex::new(BTreeMap::new()));
        let questions: QuestionCell = Arc::new(Mutex::new(Vec::new()));
        let control = ClaudeControl {
            child: child_cell,
            stdin: stdin_cell,
            cancelled,
            exit,
            permissions,
            questions,
        };
        let pump_control = control.clone();
        thread::spawn(move || pump(stdout, sender, pump_control, secrets));
        Ok(AgentHandle::new(receiver, Box::new(control)))
    }
}

#[cfg(test)]
#[path = "../tests/unit/claude_permissions_tests.rs"]
mod claude_permissions_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_layout_tests.rs"]
mod claude_layout_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_quota_tests.rs"]
mod claude_quota_tests;

#[cfg(test)]
#[path = "../tests/unit/claude_interactive_tests.rs"]
mod claude_interactive_tests;

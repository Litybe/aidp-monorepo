//! Claude Code provider: command-line construction and stream-json events over a [`ProcessRunner`].

use aidp_agents::config::CLAUDE_HOME_DIR;
pub(crate) use aidp_agents::config::CLAUDE_PROGRAM;
use aidp_agents::config::CLAUDE_PROVIDER;
use aidp_util::env::CLAUDE_PROJECTS_DIR_ENV;
use std::collections::BTreeMap;
use std::io::Write;
use std::ops::ControlFlow;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use aidp_agents::models::constants::child_process::{NO_STDOUT_MESSAGE, PERSONA_SEPARATOR};
use aidp_agents::{
    AgentAnswer, AgentControl, AgentError, AgentEvent, AgentHandle, AgentImage, AgentProvider,
    AgentSpec, Capabilities, CompletionRequest, ExitReason, ExternalSession,
    ExternalSessionSummary, InteractiveCommand, InteractiveRequest, ModelChoice, OwnedSession,
    PermissionMode, PermissionPolicy, ProbeCommand, ProviderEntry, ProviderLayout, QuotaReport,
    QuotaSubscription, VoiceSetupReport, VoiceSupport,
};
use aidp_core::process_runner::{
    for_each_line, wait_for_child, ProcessRunner, ProcessSpec, SpawnedChild,
};
use aidp_provider_stdio::models::constants::child_process::STREAM_JSON;
use aidp_provider_stdio::streams::closed_input;
use aidp_provider_stdio::ExitSignal;
use aidp_util::sync::{lock, try_lock};
use serde_json::Value;

use crate::claude_paths;
use crate::claude_stdin_lines;
use crate::claude_stream::ClaudeStreamNormalizer;
use crate::models::claude_control::ClaudeControl;
use crate::models::constants::claude_catalog::{CLAUDE_EFFORTS, EFFORT_MODELS, PLAIN_MODELS};
use crate::models::constants::claude_credentials::CLAUDE_CONFIG_DIR_ENV;
use crate::models::constants::claude_oneshot::MODEL_FLAG;
use crate::models::constants::claude_profile::{
    ADD_DIR_FLAG, ALLOWED_TOOLS_FLAG, DISALLOWED_TOOLS_FLAG,
};
use crate::models::constants::claude_quota::QUOTA_MARKERS;
use crate::models::constants::claude_workspace::{
    HOME_AGENTS_DIR, HOME_COMMANDS_DIR, HOME_SETTINGS_FILE, HOME_SKILLS_DIR, HOME_TRANSCRIPTS_DIR,
    LOCAL_SETTINGS_FILE,
};
use crate::models::enums::{
    ContentBlockType, ControlSubtype, PermissionBehavior, StreamMessageType, TextBlockType,
};
use crate::models::stream_tool_input::StreamToolInput;
use crate::models::tool_rules::ToolRules;
pub use crate::models::ClaudeCodeProvider;
use crate::models::{
    ClaudeQuestionState, ContentBlock, ImageBlock, ImageSource, InterruptRequestBody,
    InterruptRequestLine, PermissionDecision, QuestionAnswersInput, ReplyContent, TextBlock,
    ToolResultBlock,
};

/// Provider id of the Claude Code CLI.
pub const CLAUDE_PROVIDER_ID: &str = CLAUDE_PROVIDER;
pub(crate) const BASE_CLAUDE_ARGS: &[&str] = &[
    "-p",
    "--output-format",
    STREAM_JSON,
    "--input-format",
    STREAM_JSON,
    "--verbose",
    "--permission-mode",
];
const EFFORT_FLAG: &str = "--effort";
const MAX_BUDGET_FLAG: &str = "--max-budget-usd";
const RESUME_FLAG: &str = "--resume";
const FORK_SESSION_FLAG: &str = "--fork-session";
const SESSION_ID_FLAG: &str = "--session-id";

/// When an owned session started, as an RFC 3339 instant.
fn started_iso(row: &OwnedSession) -> String {
    aidp_util::time::iso_millis(
        chrono::DateTime::from_timestamp_millis(row.started_at_ms).unwrap_or_default(),
    )
}

/// The sessions of an alias in `project_path`: its registry rows, each enriched by the transcript scan when one has the id.
fn alias_sessions(
    owned: &[OwnedSession],
    project_path: &str,
    scanned: &[ExternalSession],
) -> Vec<ExternalSession> {
    owned
        .iter()
        .filter(|row| aidp_util::paths::same_path(row.cwd.trim(), project_path.trim()))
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
const NO_HOME_MESSAGE: &str = "cannot locate the home directory";
const LABEL_SEPARATOR: &str = ", ";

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
        crate::claude_profile::validate_push_branch(branch)?;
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
    let rules = tool_rules(spec, headless)?;
    let mut args = claude_args(&claude_tail(spec, &rules), persona.as_deref());
    if spec.strict_mcp_config == Some(true)
        || spec.mcp_servers.is_some()
        || spec.mcp_configuration.is_some()
        || spec.mcp_hub.is_some()
    {
        args.push(crate::models::constants::launch_policy::STRICT_MCP_FLAG.to_string());
    }
    if !spec.autonomous && !rules.deny.is_empty() {
        args.push(DISALLOWED_TOOLS_FLAG.to_string());
        args.extend(rules.deny);
    }
    Ok(args)
}

/// Every allow and deny rule of `spec`: the autonomous profile, then what the host adds.
fn tool_rules(spec: &AgentSpec, headless: bool) -> Result<ToolRules, AgentError> {
    let mut rules = if spec.autonomous {
        crate::claude_profile::autonomous_rules(
            spec.ask_questions,
            spec.allowed_push_branch.as_deref(),
        )?
    } else {
        ToolRules::default()
    };
    rules.allow.extend(spec.allowed_tools.iter().cloned());
    rules
        .allow
        .extend(spec.additional_allowed_tools.iter().cloned());
    let headless_denied: &[&str] = if headless {
        aidp_agents::models::constants::launch_policy::HEADLESS_DENIED_COMMANDS
    } else {
        &[]
    };
    for command in spec
        .denied_shell_commands
        .iter()
        .map(String::as_str)
        .chain(headless_denied.iter().copied())
    {
        rules.deny.extend([
            format!("Bash({command}:*)"),
            format!("Bash(rtk {command}:*)"),
        ]);
    }
    for (server, tools) in &spec.denied_mcp_tools {
        rules
            .deny
            .extend(tools.iter().map(|tool| format!("mcp__{server}__{tool}")));
    }
    Ok(rules)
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

/// The neutral spelling of a mode Claude Code reported, or the raw text when it is unknown.
pub(crate) fn neutral_mode_name(reported: String) -> String {
    PermissionMode::parse(&reported).map_or(reported, |mode| mode.as_wire_str().to_string())
}

/// The argv tail after [`BASE_CLAUDE_ARGS`]: mode, model, effort, budget, resume, the autonomous
/// denies, the allow rules, extra directories.
pub(crate) fn claude_tail(spec: &AgentSpec, rules: &ToolRules) -> Vec<String> {
    let mut tail = vec![spec.permission_mode.legacy_wire_str().to_string()];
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
        tail.push(DISALLOWED_TOOLS_FLAG.to_string());
        tail.extend(rules.deny.iter().cloned());
    }
    if !rules.allow.is_empty() {
        tail.push(ALLOWED_TOOLS_FLAG.to_string());
        tail.extend(rules.allow.iter().cloned());
    }
    if !spec.add_dirs.is_empty() {
        tail.push(ADD_DIR_FLAG.to_string());
        tail.extend(
            spec.add_dirs
                .iter()
                .map(|dir| dir.to_string_lossy().to_string()),
        );
    }
    tail
}

/// The full `claude` argv: base flags, the caller's tail, then the persona when one is set.
pub(crate) fn claude_args(tail: &[String], persona: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = BASE_CLAUDE_ARGS.iter().map(|arg| arg.to_string()).collect();
    args.extend(tail.iter().cloned());
    if let Some(persona) = persona {
        args.extend(["--append-system-prompt".to_string(), persona.to_string()]);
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

/// The decision allowing or denying a tool request whose input is `input`.
fn permission_decision(allow: bool, input: Value) -> PermissionDecision {
    let (behavior, message) = if allow {
        (PermissionBehavior::Allow, None)
    } else {
        (
            PermissionBehavior::Deny,
            Some("denied by the gateway".to_string()),
        )
    };
    PermissionDecision {
        behavior,
        message,
        updated_input: allow.then_some(input),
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

impl ClaudeControl {
    fn write(&self, line: &str) -> Result<(), AgentError> {
        let mut guard = lock(&self.stdin);
        let writer = guard.as_mut().ok_or_else(closed_input)?;
        writer.write_all(line.as_bytes())?;
        writer.flush()?;
        Ok(())
    }

    /// Writes `line` with its object keys sorted, the bytes of every line but the prompt and the permission.
    fn write_sorted(&self, line: &str) -> Result<(), AgentError> {
        let value: Value = serde_json::from_str(line).map_err(std::io::Error::other)?;
        self.write(&claude_stdin_lines::line(&value)?)
    }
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

fn answer_for(answers: &[AgentAnswer], index: usize) -> Option<&AgentAnswer> {
    answers.iter().find(|answer| answer.index == index)
}

fn question_texts(questions: &Value) -> Vec<String> {
    questions
        .as_array()
        .map(|questions| {
            questions
                .iter()
                .map(|question| {
                    let text = crate::claude_stream::read::<StreamToolInput>(question).question;
                    text.as_str().unwrap_or("").to_string()
                })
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
            Some((question, text))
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
                "- {question}\n  → {}{}",
                answer.labels.join(LABEL_SEPARATOR),
                answer
                    .note
                    .as_ref()
                    .map(|note| format!("\n  note: {note}"))
                    .unwrap_or_default()
            ),
            None => format!("- {question}\n  (no answer)"),
        })
        .collect();
    format!("User answers:\n{}", lines.join("\n"))
}

impl AgentControl for ClaudeControl {
    fn cancel(&self) -> Result<(), AgentError> {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(mut stdin) = try_lock(&self.stdin) {
            stdin.take();
        }
        let killed = match lock(&self.child).as_mut() {
            Some(child) => child.kill_tree().or_else(|_| child.kill()),
            None => Ok(()),
        };
        lock(&self.stdin).take();
        Ok(killed?)
    }

    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError> {
        let input = lock(&self.permissions).remove(id).ok_or_else(|| {
            AgentError::InvalidReply(
                crate::models::constants::claude_permissions::INVALID_REQUEST.to_string(),
            )
        })?;
        claude_stdin_lines::control_response(id, permission_decision(allow, input.clone()))
            .and_then(|line| self.write(&line))
            .inspect_err(|_| {
                lock(&self.permissions).insert(id.to_string(), input);
            })
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(self.exit.wait())
    }

    fn send_message(&self, text: &str, images: &[AgentImage]) -> Result<(), AgentError> {
        self.write_sorted(&claude_stdin_lines::user_line(reply_content(text, images))?)
    }

    fn send_prompt(&self, text: &str) -> Result<(), AgentError> {
        if lock(&self.stdin).is_none() {
            return Ok(());
        }
        self.write(&claude_stdin_lines::user_line(ReplyContent::Text(
            text.to_string(),
        ))?)
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let request = InterruptRequestLine {
            message_type: StreamMessageType::ControlRequest,
            request_id: uuid::Uuid::new_v4().to_string(),
            request: InterruptRequestBody {
                subtype: ControlSubtype::Interrupt,
            },
        };
        self.write_sorted(&claude_stdin_lines::line(&request)?)
    }

    fn answer_question(&self, id: &str, answers: &[AgentAnswer]) -> Result<(), AgentError> {
        let state = lock(&self.questions)
            .iter()
            .find(|state| state.id == id)
            .cloned()
            .ok_or_else(|| {
                AgentError::InvalidReply("the question is no longer pending".to_string())
            })?;
        let line = match &state.control_request_id {
            Some(request_id) => {
                let input = QuestionAnswersInput {
                    questions: state.questions.clone(),
                    answers: control_answers(&state.questions, answers),
                };
                claude_stdin_lines::control_response(
                    request_id,
                    PermissionDecision {
                        behavior: PermissionBehavior::Allow,
                        message: None,
                        updated_input: Some(to_value(&input)?),
                    },
                )?
            }
            None => claude_stdin_lines::user_line(ReplyContent::Blocks(vec![
                ContentBlock::ToolResult(ToolResultBlock {
                    block_type: ContentBlockType::ToolResult,
                    tool_use_id: state.id.clone(),
                    content: fallback_text(&state.questions, answers),
                }),
            ]))?,
        };
        self.write_sorted(&line)?;
        lock(&self.questions).retain(|pending| pending.id != id);
        Ok(())
    }

    fn close_input(&self) -> Result<(), AgentError> {
        let mut stdin = try_lock(&self.stdin)
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::WouldBlock))?;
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
    for_each_line(stdout, |line| {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return ControlFlow::Continue(());
        }
        for event in normalizer.events_for_line(trimmed) {
            if let AgentEvent::PermissionRequest { id, input, .. } = &event {
                lock(&permissions).insert(id.clone(), input.clone());
            }
            let _ = events.send(aidp_agents::redact::redact_event(&secrets, event));
        }
        ControlFlow::Continue(())
    });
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

    /// Where this provider's CLI keeps its transcripts: under the entry's `CLAUDE_CONFIG_DIR`, else
    /// where [`claude_paths::projects_dir`] says.
    fn transcripts_dir(&self) -> Option<std::path::PathBuf> {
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
            .map(|folder| claude_paths::config_projects_dir(&folder))
            .or_else(claude_paths::projects_dir)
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
            None => "Claude".to_string(),
        }
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resume: true,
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
        if crate::claude_sessions::valid_id(session_id) {
            return Ok(());
        }
        Err(AgentError::Config(
            aidp_agents::invalid_session_id_message!("claude", "session id").to_string(),
        ))
    }

    fn find_session(&self, project_path: &str, session_id: &str) -> Result<String, AgentError> {
        let folder = self
            .transcripts_dir()
            .ok_or_else(|| AgentError::Config(NO_HOME_MESSAGE.to_string()))?;
        crate::claude_sessions::find(&folder, project_path, session_id).map(|found| found.id)
    }

    fn session_history(
        &self,
        cwd: &str,
        session_id: &str,
    ) -> Result<Vec<serde_json::Value>, AgentError> {
        let folder = self
            .transcripts_dir()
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
            .transcripts_dir()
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
            .transcripts_dir()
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
        let program = self.executable()?.to_string_lossy().into_owned();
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
        if self.pinned_program() {
            crate::claude_runner::claude_pinned_program(&self.program)
        } else {
            crate::claude_runner::claude_program(&self.program)
        }
    }

    /// Only an alias has an endpoint to ask: the built-in `claude` entry may not set an environment.
    fn quota(&self, _known: Option<&QuotaSubscription>) -> Option<QuotaReport> {
        crate::claude_quota::free_llm_report(&self.id, self.alias.as_ref()?)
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
        Some(CLAUDE_HOME_DIR.to_string())
    }

    fn layout(&self) -> ProviderLayout {
        let own = |path: &str| Some(path.to_string());
        ProviderLayout {
            agents_dir: own(HOME_AGENTS_DIR),
            commands_dir: own(HOME_COMMANDS_DIR),
            skills_dir: own(HOME_SKILLS_DIR),
            settings_file: own(HOME_SETTINGS_FILE),
            transcripts_dir: own(HOME_TRANSCRIPTS_DIR),
            transcripts_env: own(CLAUDE_PROJECTS_DIR_ENV),
            ..ProviderLayout::default()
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
        let mut child = self.runner.spawn(&process)?;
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
        let exit: Arc<ExitSignal> = Arc::default();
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

//! What a `hermes` launch is made of: argv, prompt, process description and the rules it cannot honour.

use std::collections::BTreeMap;
use std::path::Path;

use aidp_agents::{AgentError, AgentSpec, UnenforcedRules};
use aidp_core::process_runner::ProcessSpec;

use crate::models::constants::agentic_method::AGENTIC_METHOD;
use crate::models::constants::hermes_launch::{
    CHAT_COMMAND, FORMAT_FLAG, MODEL_FLAG, ONESHOT_FLAG, PERSONA_SEPARATOR, QUERY_FILE_FLAG,
    REASONING_FLAG, RESUME_FLAG, SESSION_ID_MAX_LENGTH, SOURCE_FLAG, SOURCE_TOOL, STDIN_FILE,
    STREAM_JSON, YOLO_FLAG,
};
use crate::models::constants::hermes_messages::{
    ALLOWED_TOOLS_RULE, ALL_TOOLS, ALL_TOOLS_LABEL, AUTONOMOUS_PROFILE_RULE, BUDGET_RULE,
    DENIED_MCP_NOTE_PREFIX, DENIED_MCP_RULE, MCP_DROPPED_NOTICE, RULE_SEPARATOR,
    UNENFORCED_REFUSAL_HEAD, UNENFORCED_REFUSAL_TAIL, UNSUPPORTED_DENY_RULES_MESSAGE,
    UNSUPPORTED_MCP_MESSAGE,
};

/// The persona of a first turn: the working method unless the process resumes a session, then the persona.
pub fn hermes_first_persona(spec: &AgentSpec) -> Option<String> {
    let method =
        (spec.agentic_method && spec.resume_session_id.is_none()).then_some(AGENTIC_METHOD);
    let persona = spec
        .persona
        .as_deref()
        .filter(|persona| !persona.trim().is_empty());
    let parts: Vec<&str> = [method, persona].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(PERSONA_SEPARATOR))
}

/// True for a Hermes session id safe on argv: `local-` and 64 hex digits is longer than the shared
/// identifier limit, so only the length differs from `aidp_agents::identifier::is_safe_identifier`.
pub fn is_hermes_session_id(value: &str) -> bool {
    value.len() <= SESSION_ID_MAX_LENGTH
        && value
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// The restrictions of `spec` the CLI cannot honour: a launch carrying one is refused unless the entry allows it.
fn refusable_rules(spec: &AgentSpec) -> Vec<String> {
    let mut rules = Vec::new();
    if spec.max_budget_usd.is_some() {
        rules.push(BUDGET_RULE.to_string());
    }
    if !spec.allowed_tools.is_empty() {
        rules.push(ALLOWED_TOOLS_RULE.to_string());
    }
    rules
}

/// What the launch of `spec` runs without, one line each: the refusable restrictions, then the
/// server the host added itself, which is dropped (a lost capability, never a looser rule).
pub fn unenforced_restrictions(spec: &AgentSpec) -> Vec<String> {
    let mut rules = refusable_rules(spec);
    if spec.autonomous {
        rules.push(AUTONOMOUS_PROFILE_RULE.to_string());
    }
    if spec.additional_mcp_configuration.is_some() {
        rules.push(MCP_DROPPED_NOTICE.to_string());
    }
    if !spec.denied_mcp_tools.is_empty() {
        rules.push(DENIED_MCP_RULE.to_string());
    }
    rules
}

/// `message` followed by an instruction not to use the MCP tools `spec` denies (hermes cannot enforce them); unchanged when none.
pub fn with_denied_mcp_note(spec: &AgentSpec, message: &str) -> String {
    if spec.denied_mcp_tools.is_empty() {
        return message.to_string();
    }
    let denied: Vec<String> = spec
        .denied_mcp_tools
        .iter()
        .map(|(server, tools)| {
            if tools.is_empty() || tools.iter().any(|tool| tool == ALL_TOOLS) {
                format!("{server} {ALL_TOOLS_LABEL}")
            } else {
                format!("{server} ({})", tools.join(RULE_SEPARATOR))
            }
        })
        .collect();
    format!(
        "{message}{DENIED_MCP_NOTE_PREFIX}{}.",
        denied.join(RULE_SEPARATOR)
    )
}

/// Refuses what the CLI cannot honour: MCP configuration the user asked for and denied shell
/// commands always (denied MCP tools are only asked of the model), every other restriction unless the entry allows launching without it.
pub fn validate_launch(spec: &AgentSpec, unenforced: UnenforcedRules) -> Result<(), AgentError> {
    if spec.mcp_configuration.is_some()
        || spec.strict_mcp_config == Some(true)
        || spec
            .mcp_servers
            .as_ref()
            .is_some_and(|servers| !servers.is_empty())
    {
        return Err(AgentError::Config(UNSUPPORTED_MCP_MESSAGE.to_string()));
    }
    if !spec.denied_shell_commands.is_empty() {
        return Err(AgentError::Config(
            UNSUPPORTED_DENY_RULES_MESSAGE.to_string(),
        ));
    }
    let rules = refusable_rules(spec);
    if rules.is_empty() || unenforced == UnenforcedRules::Allow {
        return Ok(());
    }
    Err(AgentError::Config(format!(
        "{UNENFORCED_REFUSAL_HEAD}{}{UNENFORCED_REFUSAL_TAIL}",
        rules.join(RULE_SEPARATOR)
    )))
}

/// The `hermes` argv of `spec`: one `chat --oneshot` turn, always autonomous, the query read from
/// stdin, then the entry's fixed arguments. `resume` is the session to continue. Never carries a
/// key or an endpoint: Hermes reads those from its own `config.yaml`.
pub fn hermes_args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = [
        CHAT_COMMAND,
        ONESHOT_FLAG,
        QUERY_FILE_FLAG,
        STDIN_FILE,
        FORMAT_FLAG,
        STREAM_JSON,
        YOLO_FLAG,
        SOURCE_FLAG,
        SOURCE_TOOL,
    ]
    .map(str::to_string)
    .to_vec();
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        args.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(effort) = spec.effort.as_deref().filter(|effort| !effort.is_empty()) {
        args.extend([REASONING_FLAG.to_string(), effort.to_string()]);
    }
    if let Some(resume) = resume.filter(|id| !id.is_empty()) {
        args.extend([RESUME_FLAG.to_string(), resume.to_string()]);
    }
    args.extend(fixed_args.iter().cloned());
    args
}

/// The stdin text: the persona, when there is one, then the message.
pub fn hermes_prompt(persona: Option<&str>, message: &str) -> String {
    match persona.filter(|persona| !persona.trim().is_empty()) {
        Some(persona) => format!("{persona}{PERSONA_SEPARATOR}{message}"),
        None => message.to_string(),
    }
}

/// The process description handed to the runner: the resolved program, piped stdio, an owned
/// process group (a cancel kills the CLI's children too), the working directory, the environment
/// and the inherited variables to drop, except those the launch sets itself.
pub fn hermes_process_spec(
    program: &Path,
    args: Vec<String>,
    work_dir: &Path,
    env: &BTreeMap<String, String>,
    env_remove: &[String],
) -> ProcessSpec {
    let mut spec = ProcessSpec::new(program.to_string_lossy()).args(args);
    spec.cwd = Some(work_dir.to_path_buf());
    spec.envs.clone_from(env);
    spec.env_remove = env_remove
        .iter()
        .filter(|name| !env.keys().any(|set| set.eq_ignore_ascii_case(name)))
        .cloned()
        .collect();
    spec.piped_stdin = true;
    spec.piped_stdout = true;
    spec.piped_stderr = true;
    spec.owned_process_group = true;
    spec.exact_program = true;
    spec
}

#[cfg(test)]
#[path = "../tests/unit/hermes_launch_tests.rs"]
mod tests;

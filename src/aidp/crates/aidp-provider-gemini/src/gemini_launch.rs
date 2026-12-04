//! What a `gemini` launch is made of: argv, prompt, process description and the rules it cannot honour.

use std::collections::BTreeMap;
use std::path::Path;

use aidp_agents::{AgentError, AgentSpec, PermissionMode, UnenforcedRules};
use aidp_core::process_runner::ProcessSpec;

use crate::models::constants::agentic_method::AGENTIC_METHOD;
use crate::models::constants::gemini_launch::{
    APPROVAL_MODE_FLAG, DIRECTORY_SEPARATOR, INCLUDE_DIRECTORIES_FLAG, MODEL_FLAG,
    OUTPUT_FORMAT_FLAG, PERSONA_SEPARATOR, RESUME_FLAG, STREAM_JSON,
};
use crate::models::constants::gemini_messages::{
    ALLOWED_TOOLS_RULE, AUTONOMOUS_PROFILE_RULE, AUTO_MODE_RULE, BUDGET_RULE, MCP_DROPPED_NOTICE,
    PUSH_BRANCH_RULE_PREFIX, RULE_SEPARATOR, UNENFORCED_REFUSAL_HEAD, UNENFORCED_REFUSAL_TAIL,
    UNSUPPORTED_DENY_RULES_MESSAGE, UNSUPPORTED_MCP_MESSAGE,
};
use crate::models::enums::GeminiApprovalMode;

/// The restrictions of `spec` the CLI cannot honour: a launch carrying one is refused unless the entry allows it.
fn refusable_rules(spec: &AgentSpec) -> Vec<String> {
    let mut rules = Vec::new();
    if spec.permission_mode == PermissionMode::Auto {
        rules.push(AUTO_MODE_RULE.to_string());
    }
    if spec.max_budget_usd.is_some() {
        rules.push(BUDGET_RULE.to_string());
    }
    if !spec.allowed_tools.is_empty() {
        rules.push(ALLOWED_TOOLS_RULE.to_string());
    }
    if spec.autonomous {
        rules.push(AUTONOMOUS_PROFILE_RULE.to_string());
        if let Some(branch) = &spec.allowed_push_branch {
            rules.push(format!("{PUSH_BRANCH_RULE_PREFIX}{branch}"));
        }
    }
    rules
}

/// What the launch of `spec` runs without, one line each: the refusable restrictions, then the
/// server the host added itself, which is dropped (a lost capability, never a looser rule).
pub fn unenforced_restrictions(spec: &AgentSpec) -> Vec<String> {
    let mut rules = refusable_rules(spec);
    if spec.additional_mcp_configuration.is_some() {
        rules.push(MCP_DROPPED_NOTICE.to_string());
    }
    rules
}

/// Refuses what the CLI cannot honour: MCP configuration the user asked for and explicit deny
/// rules always, every other restriction unless the entry allows launching without it.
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
    if !spec.denied_shell_commands.is_empty() || !spec.denied_mcp_tools.is_empty() {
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

/// The `gemini` argv of `spec`: the entry's fixed arguments, then the flags of the launch. `resume`
/// is the provider session to continue.
pub fn gemini_args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String> {
    let mut args = fixed_args.to_vec();
    args.extend([
        OUTPUT_FORMAT_FLAG.to_string(),
        STREAM_JSON.to_string(),
        APPROVAL_MODE_FLAG.to_string(),
        GeminiApprovalMode::for_permission_mode(spec.permission_mode)
            .as_str()
            .to_string(),
    ]);
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        args.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(resume) = resume.filter(|id| !id.is_empty()) {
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
    args
}

/// The persona of a first turn: the working method unless the process resumes a session, then the persona.
pub fn gemini_first_persona(spec: &AgentSpec) -> Option<String> {
    let method =
        (spec.agentic_method && spec.resume_session_id.is_none()).then_some(AGENTIC_METHOD);
    let persona = spec
        .persona
        .as_deref()
        .filter(|persona| !persona.trim().is_empty());
    let parts: Vec<&str> = [method, persona].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(PERSONA_SEPARATOR))
}

/// The stdin text: the persona, when there is one, then the message.
pub fn gemini_prompt(persona: Option<&str>, message: &str) -> String {
    match persona.filter(|persona| !persona.trim().is_empty()) {
        Some(persona) => format!("{persona}{PERSONA_SEPARATOR}{message}"),
        None => message.to_string(),
    }
}

/// The process description handed to the runner: the resolved program, piped stdio, an owned
/// process group (a cancel kills the CLI's children too), the working directory, the environment
/// and the inherited variables to drop, except those the launch sets itself.
pub fn gemini_process_spec(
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
#[path = "../tests/unit/gemini_launch_tests.rs"]
mod tests;

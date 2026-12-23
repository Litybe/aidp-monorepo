//! What a `hermes` launch is made of: argv, prompt, process description and the rules it cannot honour.

use aidp_agents::{AgentError, AgentSpec, UnenforcedRules};

use crate::models::constants::hermes_acp::{CUSTOM_PROVIDER_PREFIX, PROVIDER_SEPARATOR};
use crate::models::constants::hermes_launch::{
    CHAT_COMMAND, FORMAT_FLAG, MODEL_FLAG, ONESHOT_FLAG, QUERY_FILE_FLAG, REASONING_FLAG,
    RESUME_FLAG, SESSION_ID_MAX_LENGTH, SOURCE_FLAG, SOURCE_TOOL, STDIN_FILE, STREAM_JSON,
    YOLO_FLAG,
};
use crate::models::constants::hermes_messages::{
    ALLOWED_TOOLS_RULE, AUTONOMOUS_PROFILE_RULE, BUDGET_RULE, DENIED_MCP_RULE, MCP_DROPPED_NOTICE,
    RULE_SEPARATOR, UNENFORCED_REFUSAL_HEAD, UNENFORCED_REFUSAL_TAIL,
    UNSUPPORTED_DENY_RULES_MESSAGE, UNSUPPORTED_MCP_MESSAGE,
};
use crate::models::constants::hermes_usage::{PROVIDER_FLAG, PROVIDER_FLAG_PREFIX};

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
    let mut provider_chosen = false;
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        if let Some((provider, bare)) = split_provider_model(model) {
            args.extend([PROVIDER_FLAG.to_string(), provider.to_string()]);
            args.extend([MODEL_FLAG.to_string(), bare.to_string()]);
            provider_chosen = true;
        } else {
            args.extend([MODEL_FLAG.to_string(), model.to_string()]);
        }
    }
    if let Some(effort) = spec.effort.as_deref().filter(|effort| !effort.is_empty()) {
        args.extend([REASONING_FLAG.to_string(), effort.to_string()]);
    }
    if let Some(resume) = resume.filter(|id| !id.is_empty()) {
        args.extend([RESUME_FLAG.to_string(), resume.to_string()]);
    }
    let mut fixed = fixed_args.iter();
    while let Some(arg) = fixed.next() {
        if provider_chosen && arg == PROVIDER_FLAG {
            fixed.next();
        } else if !(provider_chosen && arg.starts_with(PROVIDER_FLAG_PREFIX)) {
            args.push(arg.clone());
        }
    }
    args
}

/// `custom:<name>:<model>` is `("custom:<name>", model)`, `<provider>:<model>` is `(provider, model)`;
/// `None` for a model with no provider prefix.
pub fn split_provider_model(model: &str) -> Option<(&str, &str)> {
    let split_at = if model.starts_with(CUSTOM_PROVIDER_PREFIX) {
        let name_start = CUSTOM_PROVIDER_PREFIX.len();
        name_start + model[name_start..].find(PROVIDER_SEPARATOR)?
    } else {
        model.find(PROVIDER_SEPARATOR)?
    };
    let (provider, bare) = (&model[..split_at], &model[split_at + 1..]);
    (!provider.is_empty()
        && provider != CUSTOM_PROVIDER_PREFIX.trim_end_matches(PROVIDER_SEPARATOR)
        && !bare.is_empty())
    .then_some((provider, bare))
}

#[cfg(test)]
#[path = "../tests/unit/hermes_launch_tests.rs"]
mod tests;

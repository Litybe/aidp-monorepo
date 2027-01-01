//! The parts of a launch every CLI shares: process description, environment, persona and prompt.

use aidp_agents::models::agent_spec::denies_whole_server;
use std::collections::BTreeMap;
use std::path::Path;

use aidp_agents::models::constants::child_process::PERSONA_SEPARATOR;
use aidp_agents::{
    models::{
        agent_spec::AgentSpec,
        enums::{agent_error::AgentError, permission_mode::PermissionMode},
    },
    UnenforcedRules,
};
use aidp_core::models::process::ProcessSpec;

use crate::models::constants::launch::{ALL_TOOLS_LABEL, DENIED_MCP_NOTE_PREFIX, RULE_SEPARATOR};
use crate::models::launch_policy::LaunchPolicy;

/// Whether `name` starts with one of the `prefixes` only a provider entry may set.
pub fn is_reserved_env(prefixes: &[&str], name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    prefixes.iter().any(|prefix| upper.starts_with(prefix))
}

/// The child environment, where the entry's `provider_env` wins over the launch's and alone sets a
/// reserved name, and the values to mask in what the session reports.
pub fn launch_env(
    spec: &AgentSpec,
    provider_env: BTreeMap<String, String>,
    reserved_prefixes: &[&str],
) -> (BTreeMap<String, String>, Vec<String>) {
    let mut env = spec.env.clone();
    env.retain(|name, _| !is_reserved_env(reserved_prefixes, name));
    let secrets = aidp_agents::redact::secret_values(&provider_env);
    env.extend(provider_env);
    (env, secrets)
}

/// The persona of a first turn; the working method comes from the runtime itself, never from aidp.
pub fn first_persona(spec: &AgentSpec) -> Option<String> {
    spec.persona
        .as_deref()
        .filter(|persona| !persona.trim().is_empty())
        .map(str::to_string)
}

/// The stdin text: the persona, when there is one, then the message.
pub fn prompt(persona: Option<&str>, message: &str) -> String {
    match persona.filter(|persona| !persona.trim().is_empty()) {
        Some(persona) => format!("{persona}{PERSONA_SEPARATOR}{message}"),
        None => message.to_string(),
    }
}

/// `message` followed by an instruction not to use the MCP tools `spec` denies; unchanged when none.
pub fn with_denied_mcp_note(spec: &AgentSpec, message: &str) -> String {
    if spec.denied_mcp_tools.is_empty() {
        return message.to_string();
    }
    let denied: Vec<String> = spec
        .denied_mcp_tools
        .iter()
        .map(|(server, tools)| {
            if denies_whole_server(tools) {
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

/// The process description handed to the runner: the resolved program, piped stdio, an owned
/// process group (a cancel kills the CLI's children too), the working directory, the environment
/// and the inherited variables to drop, except those the launch sets itself.
pub fn process_spec(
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

/// The restrictions of `spec` the CLI cannot honour: a launch carrying one is refused unless the entry allows it.
fn refusable_rules(spec: &AgentSpec, policy: &LaunchPolicy) -> Vec<String> {
    let mut rules = Vec::new();
    if let Some(rule) = policy.auto_mode_rule {
        if spec.permission_mode == PermissionMode::Auto {
            rules.push(rule.to_string());
        }
    }
    if spec.max_budget_usd.is_some() {
        rules.push(policy.budget_rule.to_string());
    }
    if !spec.allowed_tools.is_empty() {
        rules.push(policy.allowed_tools_rule.to_string());
    }
    if let Some(prefix) = policy.refused_push_branch_prefix {
        if spec.autonomous {
            rules.push(policy.autonomous_rule.to_string());
            if let Some(branch) = &spec.allowed_push_branch {
                rules.push(format!("{prefix}{branch}"));
            }
        }
    }
    rules
}

/// What the launch of `spec` runs without, one line each: the refusable restrictions, what the CLI
/// is only told, then the host's own MCP server, dropped (a lost capability, never a looser rule).
pub fn unenforced_restrictions(spec: &AgentSpec, policy: &LaunchPolicy) -> Vec<String> {
    let mut rules = refusable_rules(spec, policy);
    if policy.refused_push_branch_prefix.is_none() && spec.autonomous {
        rules.push(policy.autonomous_rule.to_string());
    }
    if spec.additional_mcp_configuration.is_some() {
        rules.push(policy.mcp_dropped_notice.to_string());
    }
    if let Some(note) = policy.denied_mcp_note {
        if !spec.denied_mcp_tools.is_empty() {
            rules.push(note.to_string());
        }
    }
    rules
}

/// Refuses MCP configuration and denied shell commands always, denied MCP tools when the CLI cannot
/// even be asked, every other restriction unless the entry allows launching without it.
pub fn check_launch(
    spec: &AgentSpec,
    unenforced: UnenforcedRules,
    policy: &LaunchPolicy,
) -> Result<(), AgentError> {
    if spec.mcp_configuration.is_some()
        || spec.strict_mcp_config == Some(true)
        || spec
            .mcp_servers
            .as_ref()
            .is_some_and(|servers| !servers.is_empty())
    {
        return Err(AgentError::InvalidReply(policy.unsupported_mcp.to_string()));
    }
    if !spec.denied_shell_commands.is_empty()
        || (policy.denied_mcp_note.is_none() && !spec.denied_mcp_tools.is_empty())
    {
        return Err(AgentError::InvalidReply(
            policy.unsupported_deny_rules.to_string(),
        ));
    }
    let rules = refusable_rules(spec, policy);
    if rules.is_empty() || unenforced == UnenforcedRules::Allow {
        return Ok(());
    }
    Err(AgentError::InvalidReply(format!(
        "{}{}{}",
        policy.refusal_head,
        rules.join(RULE_SEPARATOR),
        policy.refusal_tail
    )))
}

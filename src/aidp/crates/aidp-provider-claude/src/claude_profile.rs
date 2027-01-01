//! The Claude rules of an autonomous session: deny list and push-branch rules.

use aidp_agents::models::enums::agent_error::AgentError;

use crate::models::constants::claude_profile::{
    ALLOW_PUSH_HEAD_PREFIX, ALLOW_PUSH_ORIGIN_PREFIX, ALLOW_PUSH_TRACKING, ASK_USER_QUESTION_TOOL,
    BRANCH_DOUBLE_DOT, BRANCH_FORBIDDEN_CHARS, BRANCH_FORBIDDEN_LEADING, DENY_RULES,
    PUSH_BRANCH_DENY_RULES, RULE_SUFFIX,
};
use crate::models::enums::claude_error::ClaudeError;
use crate::models::tool_rules::ToolRules;

/// Rejects empty names, whitespace, `..`, a leading `-` and rule glob characters.
pub fn validate_push_branch(branch: &str) -> Result<(), ClaudeError> {
    let invalid = branch.is_empty()
        || branch
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        || branch.contains(BRANCH_DOUBLE_DOT)
        || branch.starts_with(BRANCH_FORBIDDEN_LEADING)
        || branch.contains(BRANCH_FORBIDDEN_CHARS);
    if invalid {
        return Err(ClaudeError::InvalidPushBranch(branch.to_string()));
    }
    Ok(())
}

/// Allow rules for `git push origin <branch>`, `HEAD:<branch>` and a plain `git push`.
pub fn push_branch_allow_rules(branch: &str) -> Result<Vec<String>, ClaudeError> {
    validate_push_branch(branch)?;
    Ok(vec![
        ALLOW_PUSH_TRACKING.to_string(),
        format!("{ALLOW_PUSH_ORIGIN_PREFIX}{branch}{RULE_SUFFIX}"),
        format!("{ALLOW_PUSH_HEAD_PREFIX}{branch}{RULE_SUFFIX}"),
    ])
}

/// Autonomous rules: `AskUserQuestion` (unless the agent may ask) and every deny rule; a push
/// branch adds the extra denies and the push allow rules.
pub(crate) fn autonomous_rules(
    ask_questions: bool,
    branch: Option<&str>,
) -> Result<ToolRules, AgentError> {
    let mut rules = ToolRules::default();
    if !ask_questions {
        rules.deny.push(ASK_USER_QUESTION_TOOL.to_string());
    }
    rules
        .deny
        .extend(DENY_RULES.iter().map(|rule| rule.to_string()));
    if let Some(branch) = branch {
        rules.allow = push_branch_allow_rules(branch)?;
        rules
            .deny
            .extend(PUSH_BRANCH_DENY_RULES.iter().map(|rule| rule.to_string()));
    }
    Ok(rules)
}

#[cfg(test)]
#[path = "../tests/unit/claude_profile_tests.rs"]
mod tests;

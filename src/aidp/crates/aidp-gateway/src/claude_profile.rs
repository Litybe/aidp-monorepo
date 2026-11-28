//! The Claude rules of an autonomous session: deny list, push-branch rules and `permissions.json`.

use std::path::Path;

use aidp_agents::AgentError;

use crate::models::constants::claude_profile::{
    ALLOWED_TOOLS_FLAG, ALLOW_PUSH_HEAD_PREFIX, ALLOW_PUSH_ORIGIN_PREFIX, ALLOW_PUSH_TRACKING,
    ASK_USER_QUESTION_TOOL, BRANCH_DOUBLE_DOT, BRANCH_FORBIDDEN_CHARS, BRANCH_FORBIDDEN_LEADING,
    DENY_RULES, DISALLOWED_TOOLS_FLAG, INVALID_PUSH_BRANCH_MESSAGE, PERMISSIONS_FILE,
    PUSH_BRANCH_DENY_RULES, RULE_SUFFIX,
};
use crate::models::enums::SessionProfile;
use crate::models::session_permissions::SessionPermissions;
use crate::store::write_json;

/// Rejects empty names, whitespace, `..`, a leading `-` and rule glob characters.
pub fn validate_push_branch(branch: &str) -> anyhow::Result<()> {
    let invalid = branch.is_empty()
        || branch
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        || branch.contains(BRANCH_DOUBLE_DOT)
        || branch.starts_with(BRANCH_FORBIDDEN_LEADING)
        || branch.contains(BRANCH_FORBIDDEN_CHARS);
    if invalid {
        anyhow::bail!("{INVALID_PUSH_BRANCH_MESSAGE}: {branch:?}");
    }
    Ok(())
}

/// Allow rules for `git push origin <branch>`, `HEAD:<branch>` and a plain `git push`.
pub fn push_branch_allow_rules(branch: &str) -> anyhow::Result<Vec<String>> {
    validate_push_branch(branch)?;
    Ok(vec![
        ALLOW_PUSH_TRACKING.to_string(),
        format!("{ALLOW_PUSH_ORIGIN_PREFIX}{branch}{RULE_SUFFIX}"),
        format!("{ALLOW_PUSH_HEAD_PREFIX}{branch}{RULE_SUFFIX}"),
    ])
}

/// Autonomous permissions; with a push branch the deny list gains the extra push rules.
pub fn permissions_for_push_branch(branch: Option<&str>) -> anyhow::Result<SessionPermissions> {
    let mut permissions = SessionPermissions::autonomous();
    if let Some(branch) = branch {
        validate_push_branch(branch)?;
        permissions
            .deny
            .extend(PUSH_BRANCH_DENY_RULES.iter().map(|rule| rule.to_string()));
    }
    Ok(permissions)
}

/// The launch tail of an autonomous session: `AskUserQuestion` (unless the agent may ask) and
/// every deny rule disallowed; with a push branch, the extra denies and the push allow rules follow.
pub(crate) fn autonomous_tail(
    mut tail: Vec<String>,
    ask_questions: bool,
    branch: Option<&str>,
) -> Result<Vec<String>, AgentError> {
    tail.push(DISALLOWED_TOOLS_FLAG.to_string());
    if !ask_questions {
        tail.push(ASK_USER_QUESTION_TOOL.to_string());
    }
    tail.extend(SessionPermissions::autonomous().deny);
    if let Some(branch) = branch {
        let permissions = permissions_for_push_branch(Some(branch))
            .map_err(|error| AgentError::Config(error.to_string()))?;
        tail.extend(permissions.deny.into_iter().skip(DENY_RULES.len()));
        tail.push(ALLOWED_TOOLS_FLAG.to_string());
        tail.extend(
            push_branch_allow_rules(branch)
                .map_err(|error| AgentError::Config(error.to_string()))?,
        );
    }
    Ok(tail)
}

/// Writes `permissions.json` (atomic) into `state_dir` for autonomous sessions; a no-op otherwise.
pub fn write_permissions(profile: SessionProfile, state_dir: &Path) -> anyhow::Result<()> {
    write_permissions_for_push_branch(profile, state_dir, None)
}

/// Writes `permissions.json` with the push-branch deny rules; a no-op unless autonomous.
pub fn write_permissions_for_push_branch(
    profile: SessionProfile,
    state_dir: &Path,
    branch: Option<&str>,
) -> anyhow::Result<()> {
    if profile != SessionProfile::Autonomous {
        return Ok(());
    }
    write_json(
        &state_dir.join(PERMISSIONS_FILE),
        &permissions_for_push_branch(branch)?,
    )
}

#[cfg(test)]
#[path = "../tests/unit/claude_profile_tests.rs"]
mod tests;

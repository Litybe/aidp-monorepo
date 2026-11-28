//! Interactive or autonomous session profile and its launch-time effects.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::models::constants::session_profile::{
    ALLOW_PUSH_HEAD_PREFIX, ALLOW_PUSH_ORIGIN_PREFIX, ALLOW_PUSH_TRACKING, ASK_USER_QUESTION_TOOL,
    AUTONOMOUS_ENABLED, AUTONOMOUS_ENV, BRANCH_DOUBLE_DOT, BRANCH_FORBIDDEN_CHARS,
    BRANCH_FORBIDDEN_LEADING, INVALID_PUSH_BRANCH_MESSAGE, PERMISSIONS_FILE,
    PUSH_BRANCH_DENY_RULES, RULE_SUFFIX,
};
use crate::models::session_permissions::SessionPermissions;
use crate::store::write_json;

/// How a session talks to its human: it may ask questions, or it decides alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionProfile {
    #[default]
    Interactive,
    Autonomous,
}

impl SessionProfile {
    /// Autonomous when the session environment carries `AIDP_AUTONOMOUS=1`.
    pub fn from_env(env: &BTreeMap<String, String>) -> Self {
        match env.get(AUTONOMOUS_ENV).map(String::as_str) {
            Some(AUTONOMOUS_ENABLED) => Self::Autonomous,
            _ => Self::Interactive,
        }
    }

    /// Tools an autonomous session must not use: `AskUserQuestion` unless it may ask, then the deny rules.
    pub fn denied_tools(self, ask_questions: bool) -> Vec<String> {
        if self != Self::Autonomous {
            return Vec::new();
        }
        let asking = (!ask_questions).then(|| ASK_USER_QUESTION_TOOL.to_string());
        asking
            .into_iter()
            .chain(SessionPermissions::autonomous().deny)
            .collect()
    }

    /// The only branch an autonomous session may push to, once validated; `None` for any other.
    pub fn push_branch(self, branch: Option<&str>) -> anyhow::Result<Option<String>> {
        match (self, branch) {
            (Self::Autonomous, Some(branch)) => {
                Self::validate_push_branch(branch)?;
                Ok(Some(branch.to_string()))
            }
            _ => Ok(None),
        }
    }

    /// Writes `permissions.json` (atomic) into `state_dir` for autonomous sessions; a no-op otherwise.
    pub fn write_permissions(self, state_dir: &Path) -> anyhow::Result<()> {
        if self != Self::Autonomous {
            return Ok(());
        }
        write_json(
            &state_dir.join(PERMISSIONS_FILE),
            &SessionPermissions::autonomous(),
        )
    }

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
        Self::validate_push_branch(branch)?;
        Ok(vec![
            ALLOW_PUSH_TRACKING.to_string(),
            format!("{ALLOW_PUSH_ORIGIN_PREFIX}{branch}{RULE_SUFFIX}"),
            format!("{ALLOW_PUSH_HEAD_PREFIX}{branch}{RULE_SUFFIX}"),
        ])
    }

    /// Autonomous permissions; with a push branch the deny list gains the extra push rules.
    pub fn permissions_for_push_branch(
        self,
        branch: Option<&str>,
    ) -> anyhow::Result<SessionPermissions> {
        let mut permissions = SessionPermissions::autonomous();
        if let Some(branch) = branch {
            Self::validate_push_branch(branch)?;
            permissions
                .deny
                .extend(PUSH_BRANCH_DENY_RULES.iter().map(|rule| rule.to_string()));
        }
        Ok(permissions)
    }

    /// Writes `permissions.json` with the push-branch deny rules; a no-op unless autonomous.
    pub fn write_permissions_for_push_branch(
        self,
        state_dir: &Path,
        branch: Option<&str>,
    ) -> anyhow::Result<()> {
        if self != Self::Autonomous {
            return Ok(());
        }
        write_json(
            &state_dir.join(PERMISSIONS_FILE),
            &self.permissions_for_push_branch(branch)?,
        )
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/session_profile_tests.rs"]
mod tests;

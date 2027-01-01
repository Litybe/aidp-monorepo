use crate::models::constants::settings_agents::{
    DEFAULT_DISTILL_MODEL, DEFAULT_DISTILL_TIMEOUT_SECONDS, DEFAULT_EMBEDDING_MODEL,
    DEFAULT_HOOK_DEADLINE_SECONDS, DEFAULT_PR_FIX_MODEL,
};
use crate::settings::{seconds, trimmed_or, BOUND_HOOK_SECONDS, BOUND_TIMEOUT_SECONDS};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// `agents:` section: models and deadlines of the helper agents; `embedding_model` is read at each model resolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentsSettings {
    pub pr_fix_model: String,
    pub distill_model: String,
    pub distill_timeout_seconds: u64,
    pub hook_deadline_seconds: u64,
    pub embedding_model: String,
}

impl AgentsSettings {
    /// The configured model, or the default when it could be read as a command-line option.
    pub fn pr_fix_model(&self) -> &str {
        let name = trimmed_or(&self.pr_fix_model, DEFAULT_PR_FIX_MODEL);
        if is_model_name(name) {
            name
        } else {
            DEFAULT_PR_FIX_MODEL
        }
    }

    /// The configured model, or the default when it could be read as a command-line option.
    pub fn distill_model(&self) -> &str {
        let name = trimmed_or(&self.distill_model, DEFAULT_DISTILL_MODEL);
        if is_model_name(name) {
            name
        } else {
            DEFAULT_DISTILL_MODEL
        }
    }

    /// The configured folder name, or the default when it is a path or an option.
    pub fn embedding_model(&self) -> &str {
        let name = trimmed_or(&self.embedding_model, DEFAULT_EMBEDDING_MODEL);
        if is_folder_name(name) {
            name
        } else {
            DEFAULT_EMBEDDING_MODEL
        }
    }

    pub fn distill_timeout(&self) -> Duration {
        seconds(BOUND_TIMEOUT_SECONDS, self.distill_timeout_seconds)
    }

    pub fn hook_deadline(&self) -> Duration {
        Duration::from_secs(BOUND_HOOK_SECONDS.clamp(self.hook_deadline_seconds))
    }
}

/// A model name that cannot be read as a command-line option or split into arguments.
pub fn is_model_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.starts_with('-')
        && !name.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// A model name that is also one folder, not a path.
pub fn is_folder_name(name: &str) -> bool {
    is_model_name(name) && !name.contains(['/', '\\', ':']) && name != "." && name != ".."
}

impl Default for AgentsSettings {
    fn default() -> Self {
        AgentsSettings {
            pr_fix_model: DEFAULT_PR_FIX_MODEL.to_string(),
            distill_model: DEFAULT_DISTILL_MODEL.to_string(),
            distill_timeout_seconds: DEFAULT_DISTILL_TIMEOUT_SECONDS,
            hook_deadline_seconds: DEFAULT_HOOK_DEADLINE_SECONDS,
            embedding_model: DEFAULT_EMBEDDING_MODEL.to_string(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/agents_settings_tests.rs"]
mod tests;

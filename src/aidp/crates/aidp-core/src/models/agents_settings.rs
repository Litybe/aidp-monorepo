use crate::models::constants::settings_agents::{
    DEFAULT_DISTILL_MODEL, DEFAULT_DISTILL_TIMEOUT_SECONDS, DEFAULT_EMBEDDING_MODEL,
    DEFAULT_HOOK_DEADLINE_SECONDS, DEFAULT_PR_FIX_MODEL,
};
use crate::settings::{seconds, trimmed_or};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// `agents:` section: models and deadlines of the helper agents; `embedding_model` is read at daemon start.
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
    pub fn pr_fix_model(&self) -> &str {
        trimmed_or(&self.pr_fix_model, DEFAULT_PR_FIX_MODEL)
    }

    pub fn distill_model(&self) -> &str {
        trimmed_or(&self.distill_model, DEFAULT_DISTILL_MODEL)
    }

    pub fn embedding_model(&self) -> &str {
        // The name is a folder under `memory/models`: a path in it would leave that folder.
        let name = trimmed_or(&self.embedding_model, DEFAULT_EMBEDDING_MODEL);
        if name.contains(['/', '\\', ':']) || name.contains("..") {
            DEFAULT_EMBEDDING_MODEL
        } else {
            name
        }
    }

    pub fn distill_timeout(&self) -> Duration {
        seconds(self.distill_timeout_seconds)
    }

    pub fn hook_deadline(&self) -> Duration {
        seconds(self.hook_deadline_seconds)
    }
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

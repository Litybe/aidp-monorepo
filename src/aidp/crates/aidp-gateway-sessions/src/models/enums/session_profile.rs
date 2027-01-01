//! Interactive or autonomous session profile.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use aidp_gateway_base::models::constants::session_profile::AUTONOMOUS_ENABLED;
use aidp_util::env::AUTONOMOUS_ENV;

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
}

#[cfg(test)]
#[path = "../../../tests/unit/session_profile_tests.rs"]
mod tests;

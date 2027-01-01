use super::model_tier::ModelTier;
use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Sub-agent role, as a stage's `agent:` names it. `Custom` is any other name, whose registry
    /// name lives in the stage's `agent_type`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum AgentRole {
        /// Reads code, docs and tickets, and synthesises; writes only its stage dir.
        Analyzer = "analyzer",
        /// Turns analysis and requirements into a plan; writes only its stage dir.
        Planner = "planner",
        /// Produces the actual artefact, and the role a stage without `agent:` runs as.
        Executor = "executor",
        /// Audits an artefact and emits structured findings.
        Reviewer = "reviewer",
        #[serde(other)]
        Custom = "custom",
    }
}

impl AgentRole {
    /// Parses a stage's `agent:` value, mapping any unrecognised name to `Custom`.
    pub fn parse(raw: &str) -> Self {
        Self::from_label(raw).unwrap_or(Self::Custom)
    }

    /// Model of the role's Claude Code agent file: planners get the strongest one.
    pub const fn default_model(&self) -> ModelTier {
        match self {
            Self::Planner => ModelTier::High,
            _ => ModelTier::Medium,
        }
    }
}

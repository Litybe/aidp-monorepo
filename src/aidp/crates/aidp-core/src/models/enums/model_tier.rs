use aidp_agents::models::constants::model_tier::{
    FABULOUS_ALIAS, HIGH_ALIAS, LOW_ALIAS, MEDIUM_ALIAS,
};
use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Capability tier of a stage's sub-agent; the provider maps it to a model. Legacy Claude aliases still deserialize.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum ModelTier {
        #[serde(alias = "sonnet")]
        Medium = "medium",
        #[serde(alias = "opus")]
        High = "high",
        #[serde(alias = "haiku")]
        Low = "low",
        #[serde(alias = "fable")]
        Fabulous = "fabulous",
    }
}

impl ModelTier {
    /// Whether the tier is opus or above.
    pub const fn is_heavy(self) -> bool {
        match self {
            Self::High | Self::Fabulous => true,
            Self::Medium | Self::Low => false,
        }
    }

    /// The Claude Code `--model` alias of the tier, for the places that talk to Claude Code directly.
    pub const fn claude_alias(self) -> &'static str {
        match self {
            Self::Medium => MEDIUM_ALIAS,
            Self::High => HIGH_ALIAS,
            Self::Low => LOW_ALIAS,
            Self::Fabulous => FABULOUS_ALIAS,
        }
    }
}

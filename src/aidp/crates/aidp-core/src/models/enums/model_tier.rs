use serde::{Deserialize, Serialize};

/// Capability tier of a stage's sub-agent; the provider maps it to a model. Legacy Claude aliases still deserialize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    #[serde(alias = "sonnet")]
    Medium,
    #[serde(alias = "opus")]
    High,
    #[serde(alias = "haiku")]
    Low,
    #[serde(alias = "fable")]
    Fabulous,
}

impl ModelTier {
    /// Whether the tier is opus or above.
    pub const fn is_heavy(self) -> bool {
        match self {
            Self::High | Self::Fabulous => true,
            Self::Medium | Self::Low => false,
        }
    }

    /// Wire value, identical to the serialized form.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Medium => "medium",
            Self::High => "high",
            Self::Low => "low",
            Self::Fabulous => "fabulous",
        }
    }

    /// The Claude Code `--model` alias of the tier, for the places that talk to Claude Code directly.
    pub const fn claude_alias(self) -> &'static str {
        match self {
            Self::Medium => "sonnet",
            Self::High => "opus",
            Self::Low => "haiku",
            Self::Fabulous => "fable",
        }
    }
}

impl std::fmt::Display for ModelTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

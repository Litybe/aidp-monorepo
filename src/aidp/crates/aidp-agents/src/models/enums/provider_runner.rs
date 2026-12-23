use serde::{Deserialize, Serialize};

use crate::config::CLAUDE_PROVIDER;

/// Built-in runner a configured provider id launches its agents on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ProviderRunner {
    Claude,
    Gemini,
    Antigravity,
    Hermes,
}

impl ProviderRunner {
    /// Every runner, in display order.
    pub const ALL: [Self; 4] = [Self::Claude, Self::Gemini, Self::Antigravity, Self::Hermes];

    /// The word the config file uses.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Claude => CLAUDE_PROVIDER,
            Self::Gemini => "gemini",
            Self::Antigravity => "antigravity",
            Self::Hermes => "hermes",
        }
    }
}

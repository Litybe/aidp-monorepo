use serde::{Deserialize, Serialize};

use crate::config::{CLAUDE_PROGRAM, GEMINI_PROGRAM};

/// Built-in runner a configured provider id launches its agents on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderRunner {
    Claude,
    Gemini,
}

impl ProviderRunner {
    /// Every runner a configured provider can run on.
    pub const ALL: [Self; 2] = [Self::Claude, Self::Gemini];

    /// The executable this runner launches when its entry names none.
    pub const fn default_program(self) -> &'static str {
        match self {
            Self::Claude => CLAUDE_PROGRAM,
            Self::Gemini => GEMINI_PROGRAM,
        }
    }

    /// True when sessions of this runner draw on the user's subscription by default.
    pub const fn rides_subscription(self) -> bool {
        matches!(self, Self::Claude)
    }

    /// The word the config file uses.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gemini => "gemini",
        }
    }
}

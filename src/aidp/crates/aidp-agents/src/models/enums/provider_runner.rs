use serde::{Deserialize, Serialize};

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

    /// The word the config file uses.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Gemini => "gemini",
        }
    }
}

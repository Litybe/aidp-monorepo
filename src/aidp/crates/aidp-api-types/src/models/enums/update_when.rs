use serde::{Deserialize, Serialize};

/// When the launcher applies a downloaded package: once the daemon is idle, or at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum UpdateWhen {
    #[default]
    Idle,
    Now,
}

impl UpdateWhen {
    /// The wire spellings, in declaration order.
    pub const LABELS: &'static [&'static str] = &["idle", "now"];

    pub fn from_label(text: &str) -> Option<Self> {
        match text {
            "idle" => Some(Self::Idle),
            "now" => Some(Self::Now),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/update_when_tests.rs"]
mod tests;

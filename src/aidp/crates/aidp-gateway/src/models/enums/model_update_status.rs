use serde::{Deserialize, Serialize};

/// Lifecycle state of a persisted model update proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ModelUpdateStatus {
    Pending,
    Applying,
    Applied,
    Ignored,
    Failed,
}

impl ModelUpdateStatus {
    /// Whether the proposal should appear as an active inbox entry.
    pub const fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Applying | Self::Failed)
    }
}

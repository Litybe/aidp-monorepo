use serde::{Deserialize, Serialize};

/// Why a launch waits in the queue; serialized as the kebab-case wire value.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum QueueReason {
    WorkspaceBusy,
    ReadOnlyCeiling,
    GlobalCeiling,
}

impl QueueReason {
    /// The stable stored number of this reason; never renumber.
    pub const fn code(self) -> u8 {
        match self {
            QueueReason::WorkspaceBusy => 1,
            QueueReason::ReadOnlyCeiling => 2,
            QueueReason::GlobalCeiling => 3,
        }
    }

    /// The reason stored under `code`, if any.
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(QueueReason::WorkspaceBusy),
            2 => Some(QueueReason::ReadOnlyCeiling),
            3 => Some(QueueReason::GlobalCeiling),
            _ => None,
        }
    }
}

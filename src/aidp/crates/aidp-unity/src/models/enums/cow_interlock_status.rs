use crate::models::constants::cow::{INTERLOCK_BUSY, INTERLOCK_CLOSED, INTERLOCK_UNAVAILABLE};
use serde::{Deserialize, Serialize};

/// Result of the Unity Editor file-lock rename probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CowInterlockStatus {
    Closed,
    Busy,
    Unavailable,
}

impl CowInterlockStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            CowInterlockStatus::Closed => INTERLOCK_CLOSED,
            CowInterlockStatus::Busy => INTERLOCK_BUSY,
            CowInterlockStatus::Unavailable => INTERLOCK_UNAVAILABLE,
        }
    }
}

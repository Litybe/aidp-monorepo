use crate::models::memory::Memory;
use serde::{Deserialize, Serialize};

/// What `MemoryManager::add` did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddOutcome {
    pub memory: Memory,
    /// The proposal matched an existing memory, whose evidence grew.
    pub deduplicated: bool,
    /// The memory became active during this call.
    pub activated: bool,
    /// Id of an existing memory close to the new one, set when it was created anyway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similar: Option<String>,
}

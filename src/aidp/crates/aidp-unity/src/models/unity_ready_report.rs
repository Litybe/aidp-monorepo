use super::enums::ReadyBlock;
use serde::Serialize;

/// What `ensure_ready` found and did; `blocked` names the reason when `ok` is false.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct UnityReadyReport {
    pub ok: bool,
    pub branch: Option<String>,
    pub head_sha: Option<String>,
    pub pulled: bool,
    pub opened: bool,
    pub blocked: Option<ReadyBlock>,
    pub message: String,
}

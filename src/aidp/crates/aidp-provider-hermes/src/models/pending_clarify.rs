use serde_json::Value;

use super::enums::PendingClarifyKind;

/// A clarify card waiting for an answer: its request id as the host sees it and as the viewer sent it.
#[derive(Debug, Clone)]
pub struct PendingClarify {
    pub request_id: String,
    pub id: Value,
    /// Each option as (option id, name).
    pub options: Vec<(String, String)>,
    pub kind: PendingClarifyKind,
    pub multi_select: bool,
    pub question: Option<String>,
}

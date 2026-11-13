//! Native runs (`GET /api/runs/:id`, `/files`) and sessions.
use serde::Deserialize;
use serde_json::Value;

/// `GET /api/runs/:id/files`; `kind`: md | json | png | gif | other.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunFile {
    pub path: String,
    pub size: u64,
    pub kind: String,
    pub stage: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunStage {
    pub name: String,
    /// pending | running | done | failed | skipped | cancelled.
    pub status: String,
    pub reason: Option<String>,
    pub attempts: u32,
    pub resumed: bool,
    pub session_ids: Vec<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub cost_usd: Option<f64>,
    pub signals: Value,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AskOption {
    pub label: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AskQuestion {
    pub question: String,
    pub header: Option<String>,
    pub options: Vec<AskOption>,
    pub multi_select: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PendingQuestion {
    pub tool_use_id: String,
    pub questions: Vec<AskQuestion>,
}

/// The part of a `SessionRecord` the UI reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub status: String,
    pub title: Option<String>,
    pub target: Option<String>,
    pub last_text: Option<String>,
    pub pending_question: Option<PendingQuestion>,
}

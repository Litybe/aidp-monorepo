use super::PendingQuestion;
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionOrigin {
    pub kind: String,
    pub label: Option<String>,
}

/// One row of `GET /api/sessions`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionRow {
    pub id: String,
    pub status: String,
    pub title: Option<String>,
    pub target: Option<String>,
    pub template_id: Option<String>,
    pub model: Option<String>,
    pub cwd: Option<String>,
    pub claude_session_id: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub last_text: Option<String>,
    pub origin: Option<SessionOrigin>,
    pub pending_question: Option<PendingQuestion>,
}

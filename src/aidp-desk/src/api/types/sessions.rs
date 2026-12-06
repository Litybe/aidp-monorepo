use super::PendingQuestion;
use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SessionOrigin {
    pub kind: String,
    pub label: Option<String>,
}

/// `context` of a session record: fill of the context window.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ContextUsage {
    pub tokens: f64,
    pub window: f64,
    pub percent: f64,
    pub compactions: u32,
}

/// One item of the agent's own task list (`status`: pending, in_progress, completed).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AgentTask {
    pub id: String,
    pub subject: String,
    pub status: String,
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
    pub provider: Option<String>,
    pub provider_session_id: Option<String>,
    pub claude_session_id: Option<String>,
    pub started_at: Option<String>,
    pub ended_at: Option<String>,
    pub last_text: Option<String>,
    pub origin: Option<SessionOrigin>,
    pub pending_question: Option<PendingQuestion>,
    pub context: Option<ContextUsage>,
    pub tasks: Vec<AgentTask>,
}

impl SessionRow {
    /// The provider session id: the neutral key, else an older daemon's `claudeSessionId`.
    pub fn resume_id(&self) -> Option<&str> {
        self.provider_session_id
            .as_deref()
            .or(self.claude_session_id.as_deref())
    }
}

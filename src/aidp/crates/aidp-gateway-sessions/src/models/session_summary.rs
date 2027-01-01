use crate::models::enums::{SessionKind, SessionStatus};
use crate::models::{AgentTask, ContextUsage, Origin};
use serde::Serialize;

/// A session as its bus events describe it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary<'a> {
    pub archived: bool,
    pub automation_id: Option<&'a str>,
    pub automation_run_id: Option<&'a str>,
    pub context: Option<&'a ContextUsage>,
    pub engine: &'a str,
    pub kind: Option<SessionKind>,
    pub origin: &'a Origin,
    pub pinned: bool,
    pub project_id: &'a str,
    pub project_name: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub resumed: bool,
    pub session_id: &'a str,
    pub status: SessionStatus,
    pub target: Option<&'a str>,
    pub tasks: &'a [AgentTask],
    pub template_id: Option<&'a str>,
    pub title: Option<&'a str>,
    pub unread: bool,
}

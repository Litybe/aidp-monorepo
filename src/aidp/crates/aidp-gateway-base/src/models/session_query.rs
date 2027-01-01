use crate::models::enums::session_status::SessionStatus;

/// Filters of a read over the stored sessions, newest first.
#[derive(Debug, Clone, Default)]
pub struct SessionQuery {
    pub status: Option<SessionStatus>,
    pub project_id: Option<String>,
    /// Origin kinds to keep; `None` keeps every origin.
    pub origins: Option<Vec<String>>,
    /// Free text over title, template, target and project name.
    pub text: Option<String>,
    /// Inclusive lower bound on `started_at`.
    pub from: Option<String>,
    /// Exclusive upper bound on `started_at`.
    pub to: Option<String>,
    pub ticket: Option<String>,
    pub tickets: Option<Vec<String>>,
    /// Only sessions that carry a ticket key.
    pub with_ticket: bool,
    /// Only sessions whose ticket is neither merged nor cancelled; without a known ticket, those active since this instant.
    pub open_ticket_since: Option<String>,
    /// Newest activity first instead of newest start; `query` only, a paged read keeps the start order.
    pub by_activity: bool,
    pub limit: Option<usize>,
}

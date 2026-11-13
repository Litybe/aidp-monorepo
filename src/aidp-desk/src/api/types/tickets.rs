use serde::Deserialize;

/// C11: `flowSummary`, null without an active flow.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FlowSummary {
    pub flow_key: String,
    pub status: String,
    pub phase: Option<String>,
    pub step_id: Option<String>,
    pub iteration: u32,
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Milestone {
    pub title: String,
    pub due_on: Option<String>,
}

/// Ticket of `GET /api/tickets`. `status`: todo, queued, in-progress, in-review, done, blocked,
/// cancelled, or `blocked: <reason>`. `route`: code | art | map | doc. `phase`: dev | to-test | testing.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ticket {
    pub key: String,
    pub summary: String,
    pub status: String,
    pub priority: Option<String>,
    pub service: Option<String>,
    pub labels: Vec<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub tags: Vec<String>,
    pub route: Option<String>,
    pub milestone: Option<Milestone>,
    pub github_number: Option<u64>,
    pub url: Option<String>,
    pub flow_summary: Option<FlowSummary>,
    pub phase: Option<String>,
    pub branch: Option<String>,
    #[serde(rename = "blocked_reason")]
    pub blocked_reason_snake: Option<String>,
    pub blocked_reason: Option<String>,
    pub updated: Option<String>,
    pub autopilot: Option<Autopilot>,
}

/// The `autopilot` block of a ticket: the daemon keeps the blocked reason there.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Autopilot {
    pub blocked_reason: Option<String>,
}

/// `GET /api/tickets/:key`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct TicketDetail {
    pub ticket: Ticket,
    pub body: String,
}

/// `GET /api/queue` entry.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct QueueEntry {
    pub id: String,
    pub project_id: String,
    pub target: Option<String>,
    pub priority: f64,
    pub status: String,
}

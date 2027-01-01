use aidp_gateway_base::models::session_record::SessionRecord;
use serde::{Deserialize, Serialize};

/// One row of `GET /api/sessions/unified`: a provider transcript on disk or a daemon session.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct UnifiedSession {
    pub id: String,
    pub provider: String,
    pub origin: String,
    pub cwd: String,
    pub git_branch: Option<String>,
    pub first_prompt: String,
    pub started: Option<String>,
    pub modified: String,
    pub entrypoint: String,
    pub cost_usd: Option<f64>,
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub daemon_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<SessionRecord>,
}

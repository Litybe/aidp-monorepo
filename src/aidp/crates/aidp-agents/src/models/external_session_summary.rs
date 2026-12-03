use serde::{Deserialize, Serialize};

/// An interactive session a provider stored outside the gateway, listed across every project.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExternalSessionSummary {
    pub id: String,
    pub cwd: String,
    pub git_branch: Option<String>,
    pub first_prompt: String,
    pub started: Option<String>,
    pub modified: String,
    pub entrypoint: String,
    pub cost_usd: Option<f64>,
    pub model: Option<String>,
}

use serde::Serialize;

/// An interactive Claude Code session found anywhere under the user's projects directory.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeSessionSummary {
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

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum McpHubState {
    Inactive,
    /// Active, not started yet.
    Active,
    Running,
    ToFix,
    /// Forbidden by the launch of the session.
    Denied,
}

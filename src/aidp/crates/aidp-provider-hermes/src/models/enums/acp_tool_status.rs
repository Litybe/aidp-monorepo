use serde::Deserialize;

/// The final statuses of a tool call; any other one is still running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcpToolStatus {
    Completed,
    Failed,
}

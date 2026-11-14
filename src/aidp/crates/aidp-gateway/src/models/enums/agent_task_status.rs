use serde::{Deserialize, Serialize};

/// Status of one item of the agent's own task list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentTaskStatus {
    #[default]
    Pending,
    InProgress,
    Completed,
}

impl AgentTaskStatus {
    /// Parses the wire value claude writes; `None` for an unknown one.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "in_progress" => Some(Self::InProgress),
            "completed" => Some(Self::Completed),
            _ => None,
        }
    }
}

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

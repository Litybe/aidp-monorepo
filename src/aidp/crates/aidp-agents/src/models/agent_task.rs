use crate::models::enums::agent_task_status::AgentTaskStatus;
use serde::{Deserialize, Serialize};

/// One item of the task list the agent keeps with `TaskCreate`, `TaskUpdate` or `TodoWrite`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTask {
    pub id: String,
    pub subject: String,
    pub status: AgentTaskStatus,
}

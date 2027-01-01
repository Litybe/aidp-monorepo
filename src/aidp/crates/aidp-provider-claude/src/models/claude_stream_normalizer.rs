use std::collections::HashSet;

use aidp_agents::AgentTask;

use crate::models::question_cell::QuestionCell;

/// What the stream-json normalizer remembers between lines: launched `Workflow` tool uses, the task list and the questions awaiting an answer.
#[derive(Debug, Default)]
pub struct ClaudeStreamNormalizer {
    pub(crate) workflow_tool_uses: HashSet<String>,
    pub(crate) tasks: Vec<AgentTask>,
    pub(crate) questions: QuestionCell,
}

use std::collections::HashSet;

use aidp_agents::AgentTask;

/// What the stream-json normalizer remembers between lines: launched `Workflow` tool uses and the task list.
#[derive(Debug, Default)]
pub struct ClaudeStreamNormalizer {
    pub(crate) workflow_tool_uses: HashSet<String>,
    pub(crate) tasks: Vec<AgentTask>,
}

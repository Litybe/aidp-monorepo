//! Context window sizes and task tool names of the session stream.

pub const DEFAULT_CONTEXT_WINDOW: u64 = 200_000;
pub const EXTENDED_CONTEXT_WINDOW: u64 = 1_000_000;
/// Model name fragments that select the extended window; any other model gets the default.
pub const EXTENDED_CONTEXT_MARKERS: &[&str] = &["[1m]", "-1m"];
pub const MAX_AGENT_TASKS: usize = 50;
pub const SUBTYPE_COMPACT_BOUNDARY: &str = "compact_boundary";
pub const TOOL_TASK_CREATE: &str = "TaskCreate";
pub const TOOL_TASK_UPDATE: &str = "TaskUpdate";
pub const TOOL_TODO_WRITE: &str = "TodoWrite";
pub const STATUS_DELETED: &str = "deleted";
pub const TASK_ID_MARKER: char = '#';

//! Tool names, subtypes and limits of the stream-json messages `claude` writes.

pub const INIT_SUBTYPE: &str = "init";
pub const DEFAULT_NOTICE_SUBTYPE: &str = "info";
pub const SUBTYPE_COMPACT_BOUNDARY: &str = "compact_boundary";
pub const WORKFLOW_TOOL: &str = "Workflow";
pub const UNKNOWN_RATE_LIMIT_STATUS: &str = "unknown";
pub const MAX_AGENT_TASKS: usize = 50;
pub const TOOL_TASK_CREATE: &str = "TaskCreate";
pub const TOOL_TASK_UPDATE: &str = "TaskUpdate";
pub const TOOL_TODO_WRITE: &str = "TodoWrite";
pub const STATUS_DELETED: &str = "deleted";
pub const TASK_ID_MARKER: char = '#';

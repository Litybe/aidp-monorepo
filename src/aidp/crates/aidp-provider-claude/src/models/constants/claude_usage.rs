//! Names of the Claude Code transcript layout and of the prompt markers usage is attributed by.

pub const HOME_ENV_PRIMARY: &str = "USERPROFILE";
pub const HOME_ENV_FALLBACK: &str = "HOME";
pub const SUBAGENTS_DIR: &str = "subagents";
pub const WORKFLOWS_DIR: &str = "workflows";
pub const AGENT_FILE_PREFIX: &str = "agent-";
pub const JSONL_EXTENSION: &str = "jsonl";
pub const META_EXTENSION: &str = "meta.json";
pub const AGENT_TYPE_FIELD: &str = "agentType";
pub const RUN_MARKER: &str = "AIDP_RUN=";
pub const STAGE_MARKER: &str = "AIDP_STAGE=";
pub const STAGE_HEADER_PATTERN: &str = r"(?m)^# Stage `([^`]+)`";
pub const RUN_HEADER_PATTERN: &str = r"\(run `([^`]+)`\)";
pub const TASK_HEADER_PATTERN: &str = r"(?m)^## Plan task `([^`]+)`";
pub const UNIDENTIFIED_MESSAGE_PREFIX: &str = "__no_id_";
pub const CWD_KEY: &str = "\"cwd\"";

/// Bytes of a transcript's first line inspected for its `cwd`: it sits within the first few
/// hundred bytes, while the line can weigh megabytes.
pub const CWD_PREFIX_BYTES: u64 = 16 * 1024;

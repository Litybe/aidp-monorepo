//! Constants for `GET /api/unity/console`.

pub const DEFAULT_CONSOLE_LIMIT: usize = 200;
pub const MAX_CONSOLE_LIMIT: usize = 500;
pub const EDITOR_LOG_TAIL_BYTES: u64 = 262_144;
pub const MAX_STACK_LINES: usize = 24;
pub const LEVEL_ALL: &str = "all";
pub const LEVEL_ERROR: &str = "error";
pub const LEVEL_WARNING: &str = "warning";
pub const LEVEL_LOG: &str = "log";
pub const SOURCE_COMPILE: &str = "compile";
pub const SOURCE_HEARTBEAT: &str = "heartbeat";
pub const SOURCE_EDITOR_LOG: &str = "editor_log";
pub const QUERY_LEVEL: &str = "level";
pub const QUERY_LIMIT: &str = "limit";
pub const UNITY_LOG_ENV: &str = "AIDP_UNITY_EDITOR_LOG";
pub const LOCAL_APP_DATA_ENV: &str = "LOCALAPPDATA";
pub const HOME_ENV: &str = "HOME";

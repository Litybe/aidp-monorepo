//! Constants for `GET /api/unity/console`.

pub const DEFAULT_CONSOLE_LIMIT: usize = 200;
pub const MAX_CONSOLE_LIMIT: usize = 500;
pub const EDITOR_LOG_TAIL_BYTES: u64 = 262_144;
pub const MAX_STACK_LINES: usize = 24;
pub const SOURCE_COMPILE: &str = "compile";
pub const SOURCE_HEARTBEAT: &str = "heartbeat";
pub const SOURCE_EDITOR_LOG: &str = "editor_log";
pub const QUERY_LEVEL: &str = "level";
pub const QUERY_LIMIT: &str = "limit";
pub const UNITY_LOG_ENV: &str = "AIDP_UNITY_EDITOR_LOG";
pub const EDITOR_LOG_FILE: &str = "Editor.log";
pub const COMPILE_ERROR_MARKER: &str = ": error CS";
pub const COMPILE_WARNING_MARKER: &str = ": warning CS";
pub const COMPILE_CODE_PREFIX: &str = "CS";
pub const EXCEPTION_MARKER: &str = "Exception:";
pub const LOG_ERROR_MARKER: &str = "Debug:LogError";
pub const LOG_WARNING_MARKER: &str = "Debug:LogWarning";
pub const LOG_PLAIN_MARKERS: [&str; 2] = ["Debug:Log (", "Debug:Log("];
pub const ERROR_PREFIX: &str = "Error:";
pub const WARNING_PREFIX: &str = "Warning:";
pub const ASSERTION_PREFIX: &str = "Assertion failed";
pub const STACK_PREFIXES: [&str; 4] = ["at ", "UnityEngine.", "UnityEditor.", "System."];
pub const STACK_ASSETS_MARKER: &str = "(at Assets/";
pub const KEY_HEARTBEAT_LAST_ERROR: &str = "lastError";
pub const HEARTBEAT_ENTRY_ID: &str = "heartbeat-last-error";

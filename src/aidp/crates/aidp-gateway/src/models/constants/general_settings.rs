//! Keys, env variables, bounds and messages of `/api/settings/general`.

/// Second path segment of the route, after `settings`.
pub const SEGMENT_GENERAL: &str = "general";
pub const SECTION_DAEMON: &str = "daemon";
pub const SECTION_SESSIONS: &str = "sessions";

pub const KEY_VAULT: &str = "vault";
pub const KEY_CLONE_ROOT: &str = "clone_root";
pub const KEY_ALLOWED_ROOTS: &str = "daemon.allowed_roots";
pub const KEY_ALLOWED_ORIGINS: &str = "daemon.allowed_origins";
pub const KEY_MAX_CHAIN_DEPTH: &str = "daemon.max_chain_depth";
pub const KEY_AUTOMATION_MAX_UTILIZATION: &str = "daemon.automation_max_utilization";
pub const KEY_AUTO_CLOSE: &str = "sessions.auto_close";
pub const KEY_MAX_PARALLEL: &str = "sessions.max_parallel";
pub const KEY_PERMISSION_MODE: &str = "sessions.default_permission_mode";

pub const ENV_VAULT: &str = "AIDP_VAULT";
pub const ENV_ALLOWED_ROOTS: &str = "AIDP_ALLOWED_ROOTS";
pub const ENV_ALLOWED_ORIGINS: &str = "AIDP_ALLOWED_ORIGINS";
pub const ENV_MAX_CHAIN_DEPTH: &str = "AIDP_MAX_CHAIN_DEPTH";
pub const ENV_MAX_UTILIZATION: &str = "AIDP_MAX_UTILIZATION";

/// Keys a daemon restart is needed for; every other one is read at use time.
pub const RESTART_KEYS: [&str; 2] = [KEY_VAULT, KEY_ALLOWED_ORIGINS];

pub const DEFAULT_MAX_CHAIN_DEPTH: u64 = 3;
pub const DEFAULT_MAX_UTILIZATION: f64 = 0.9;
pub const DEFAULT_MAX_PARALLEL: u64 = 3;
pub const DEFAULT_PERMISSION_MODE: &str = "default";
pub const PERMISSION_MODES: [&str; 4] = ["default", "acceptEdits", "plan", "bypassPermissions"];

pub const CHAIN_DEPTH_RANGE: (u64, u64) = (1, 10);
pub const UTILIZATION_RANGE: (f64, f64) = (0.1, 1.0);
pub const MAX_PARALLEL_RANGE: (u64, u64) = (1, 16);

pub const MESSAGE_INVALID: &str = "invalid general settings";
pub const CODE_INVALID: &str = "invalid_settings";
pub const MESSAGE_UNKNOWN_KEY: &str = "unknown setting";
pub const MESSAGE_NOT_OBJECT: &str = "must be an object";
pub const MESSAGE_ABSOLUTE_PATH: &str = "must be an absolute path";
pub const MESSAGE_PATH_LIST: &str = "must be a list of absolute paths";
pub const MESSAGE_ORIGIN_LIST: &str = "must be a list of http:// or https:// origins";
pub const MESSAGE_BOOL: &str = "must be true, false or null";
pub const MESSAGE_PERMISSION_MODE: &str = "must be default, acceptEdits, plan or bypassPermissions";
pub const MESSAGE_RANGE: &str = "must be a number between";

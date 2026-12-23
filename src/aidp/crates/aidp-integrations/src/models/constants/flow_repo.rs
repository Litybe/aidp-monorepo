//! File names, config keys and defaults of the per-repository flow configuration.

pub use aidp_util::names::AIDP_DIR;

pub const FLOW_CONFIG_FILE: &str = "flow.json";
pub const USER_FLOW_KEY: &str = "flow";
pub const DEFAULT_WORKTREE_CAP: u32 = 3;
pub const READ_ERROR_PREFIX: &str = "read";
pub const PARSE_ERROR_PREFIX: &str = "parse";
pub const NOT_AN_OBJECT: &str = "must be a JSON object";

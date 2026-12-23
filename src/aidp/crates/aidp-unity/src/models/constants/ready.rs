//! Editor readiness: heartbeat, compile bridge, git commands and the blocked reasons.

pub use aidp_util::names::GIT_DIR;
pub use aidp_util::programs::GIT_PROGRAM;

pub const HEARTBEAT_FILE: [&str; 3] = [".aidp", "editor", "heartbeat.json"];
pub const COMPILE_REQUESTS_DIR: [&str; 3] = [".aidp", "compile", "requests"];
pub const COMPILE_RESULTS_DIR: [&str; 3] = [".aidp", "compile", "results"];
pub const COMPILE_REQUEST_PREFIX: &str = "ready-";
pub const HEARTBEAT_STATE_IDLE: &str = "idle";
pub const DEFAULT_STALE_SECONDS: i64 = 60;
pub const STALE_AFTER_FACTOR: i64 = 2;
pub const DEFAULT_READY_TIMEOUT_SECONDS: u64 = 600;
pub const DEFAULT_POLL_MILLIS: u64 = 2000;
pub const BLOCKED_COMPILE_FAILED: &str = "compile-failed";
pub const BLOCKED_EDITOR_CLOSED: &str = "editor-closed";
pub const BLOCKED_EDITOR_TIMEOUT: &str = "editor-timeout";
pub const BLOCKED_EDITOR_OPEN_FAILED: &str = "editor-open-failed";
pub const BLOCKED_GIT_FAILED: &str = "git-failed";
pub const MESSAGE_READY: &str = "unity editor ready";
pub const MESSAGE_COMPILE_FAILED: &str = "compile gate failed or gave no result";
pub const FLAG_PROJECT_PATH: &str = "-projectPath";
pub const DETACHED_PROCESS_FLAGS: u32 = 0x0000_0208;

pub const GIT_CHANGE_DIR: &str = "-C";
pub const GIT_FETCH: [&str; 2] = ["fetch", "origin"];
pub const GIT_REV_PARSE: [&str; 2] = ["rev-parse", "HEAD"];
pub const GIT_SHOW_CURRENT: [&str; 2] = ["branch", "--show-current"];
pub const GIT_CHECKOUT: &str = "checkout";
pub const GIT_CHECKOUT_NEW: &str = "-b";
pub const GIT_TRACK: &str = "--track";
pub const GIT_PATH_SEPARATOR: &str = "--";
pub const GIT_MERGE_FF_ONLY: [&str; 2] = ["merge", "--ff-only"];
pub const GIT_VERIFY: [&str; 2] = ["rev-parse", "--verify"];
pub const GIT_QUIET: &str = "--quiet";
pub const GIT_LOCAL_REF_PREFIX: &str = "refs/heads/";
pub const GIT_REMOTE_PREFIX: &str = "origin/";
pub const GIT_DIFF_NAMES: [&str; 3] = ["diff", "--name-only", "-z"];
pub const GIT_DIFF_IGNORE_EOL: [&str; 3] = ["diff", "--ignore-cr-at-eol", "--quiet"];
pub const NOISE_DIR_PREFIX: &str = "ProjectSettings/";
pub const NOISE_EXTENSION: &str = ".asset";
pub const NUL_SEPARATOR: char = '\0';

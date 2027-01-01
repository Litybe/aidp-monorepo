//! Editor readiness: heartbeat, compile bridge and git commands.

use aidp_core::models::constants::git;
pub use aidp_util::names::GIT_DIR;
pub use aidp_util::programs::GIT_PROGRAM;

pub const HEARTBEAT_FILE: [&str; 3] = [".aidp", "editor", "heartbeat.json"];
pub const COMPILE_REQUESTS_DIR: [&str; 3] = [".aidp", "compile", "requests"];
pub const COMPILE_RESULTS_DIR: [&str; 3] = [".aidp", "compile", "results"];
pub const COMPILE_REQUEST_PREFIX: &str = "ready-";
pub const STALE_AFTER_FACTOR: i64 = 2;
pub const DEFAULT_READY_TIMEOUT_SECONDS: u64 = 600;
pub const DEFAULT_POLL_MILLIS: u64 = 2000;
pub const MESSAGE_READY: &str = "unity editor ready";
pub const MESSAGE_COMPILE_FAILED: &str = "compile gate failed or gave no result";
pub const GIT_FETCH: [&str; 2] = [git::FETCH, git::ORIGIN_REMOTE];
pub const GIT_REV_PARSE: [&str; 2] = [git::REV_PARSE, git::HEAD_REF];
pub const GIT_SHOW_CURRENT: [&str; 2] = ["branch", "--show-current"];
pub const GIT_CHECKOUT_NEW: &str = "-b";
pub const GIT_MERGE_FF_ONLY: [&str; 2] = [git::MERGE, git::FF_ONLY_FLAG];
pub const GIT_VERIFY: [&str; 2] = [git::REV_PARSE, git::VERIFY_FLAG];
pub const GIT_REMOTE_PREFIX: &str = "origin/";
pub const GIT_DIFF_NAMES: [&str; 3] = [git::DIFF, git::NAME_ONLY_FLAG, "-z"];
pub const GIT_DIFF_IGNORE_EOL: [&str; 3] = [git::DIFF, "--ignore-cr-at-eol", git::QUIET_FLAG];
pub const NUL_SEPARATOR: char = '\0';

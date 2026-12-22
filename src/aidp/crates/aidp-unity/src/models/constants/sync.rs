//! Local editor sync: git commands, noise rules and refresh statuses.

pub const NEVER_COMMIT: &str = "ProjectSettings/TimeManager.asset";
pub const PACKAGES_LOCK: &str = "Packages/packages-lock.json";
pub const SETTINGS_PREFIX: &str = "ProjectSettings/";
pub const SETTINGS_SUFFIX: &str = ".asset";
pub const META_SUFFIX: &str = ".meta";
pub const PATH_SLASH: char = '/';
pub const META_COMMIT_MESSAGE: &str = "chore(meta): commit Unity meta files touched by the Editor";
pub const DEFAULT_BASE_BRANCH: &str = "main";
pub const DEFAULT_REFRESH_TIMEOUT_SECONDS: u64 = 180;
pub const HEARTBEAT_STALE_SECONDS: i64 = 30;
pub const REFRESH_POLL_MILLIS: u64 = 500;
pub const REFRESH_REQUEST_PREFIX: &str = "editor-sync-";
pub const DETACHED_HEAD: &str = "HEAD";
pub const BLOCKED_MESSAGE: &str =
    "tracked files modified outside the allowed list: no cleanup, no checkout";
pub const REFRESH_SKIPPED: &str = "skipped";
pub const REFRESH_OK: &str = "ok";
pub const REFRESH_COMPILE_ERRORS: &str = "compile_errors";
pub const REFRESH_TIMEOUT: &str = "timeout";
pub const REFRESH_EDITOR_CLOSED: &str = "editor_closed";
pub const MODE_CHECKOUT: &str = "checkout";
pub const MODE_RESTORE: &str = "restore";
pub const ARG_SYNC_MODE: &str = "sync mode";

pub const GIT_STATUS_ARGS: [&str; 6] = [
    "-c",
    "core.quotepath=off",
    "status",
    "--porcelain",
    "-uno",
    "-z",
];
pub const GIT_DIFF_NON_EOL: [&str; 5] = ["diff", "HEAD", "--ignore-cr-at-eol", "--name-only", "-z"];
pub const GIT_FETCH_PRUNE: [&str; 3] = ["fetch", "origin", "--prune"];
pub const GIT_CURRENT_BRANCH: [&str; 3] = ["rev-parse", "--abbrev-ref", "HEAD"];
pub const GIT_ADD: &str = "add";
pub const GIT_COMMIT_ONLY: [&str; 2] = ["commit", "--only"];
pub const GIT_MESSAGE_FLAG: &str = "-m";
pub const GIT_PUSH: [&str; 2] = ["push", "origin"];
pub const PUSH_REFSPEC_PREFIX: &str = "HEAD:refs/heads/";
pub const GIT_CHECKOUT_FORCE_NEW: &str = "-B";
pub const GIT_MERGE_FF_ONLY: [&str; 2] = ["merge", "--ff-only"];

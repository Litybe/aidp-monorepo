//! Local editor sync: git commands and noise rules.

use aidp_core::models::constants::git;

pub const NEVER_COMMIT: &str = "ProjectSettings/TimeManager.asset";
pub const PACKAGES_LOCK: &str = "Packages/packages-lock.json";
pub const SETTINGS_PREFIX: &str = "ProjectSettings/";
pub const SETTINGS_SUFFIX: &str = ".asset";
pub const PATH_SLASH: char = '/';
pub const META_COMMIT_MESSAGE: &str = "chore(meta): commit Unity meta files touched by the Editor";
pub const DEFAULT_BASE_BRANCH: &str = "main";
pub const DEFAULT_REFRESH_TIMEOUT_SECONDS: u64 = 180;
pub const REFRESH_POLL_MILLIS: u64 = 500;
pub const REFRESH_REQUEST_PREFIX: &str = "editor-sync-";
pub const BLOCKED_MESSAGE: &str =
    "tracked files modified outside the allowed list: no cleanup, no checkout";
pub const MODE_CHECKOUT: &str = "checkout";
pub const MODE_RESTORE: &str = "restore";
pub const ARG_SYNC_MODE: &str = "sync mode";

pub const GIT_STATUS_ARGS: [&str; 6] = [
    git::CONFIG_FLAG,
    "core.quotepath=off",
    git::STATUS,
    git::PORCELAIN_FLAG,
    "-uno",
    "-z",
];
pub const GIT_DIFF_NON_EOL: [&str; 5] = [
    git::DIFF,
    git::HEAD_REF,
    "--ignore-cr-at-eol",
    git::NAME_ONLY_FLAG,
    "-z",
];
pub const GIT_FETCH_PRUNE: [&str; 3] = [git::FETCH, git::ORIGIN_REMOTE, git::PRUNE_FLAG];
pub const GIT_CURRENT_BRANCH: [&str; 3] = [git::REV_PARSE, git::ABBREV_REF_FLAG, git::HEAD_REF];
pub const GIT_COMMIT_ONLY: [&str; 2] = ["commit", "--only"];
pub const GIT_PUSH: [&str; 2] = ["push", git::ORIGIN_REMOTE];
pub const PUSH_REFSPEC_PREFIX: &str = "HEAD:refs/heads/";
pub const GIT_CHECKOUT_FORCE_NEW: &str = "-B";

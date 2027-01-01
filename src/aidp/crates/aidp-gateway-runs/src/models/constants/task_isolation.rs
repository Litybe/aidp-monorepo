//! Git arguments, file names and messages used to run a plan task in an isolated worktree.

pub const ISOLATION_DIR: &str = "iso";
pub const PATCH_EXTENSION: &str = ".patch";
pub const STATE_PATCH_SUFFIX: &str = ".state.patch";
pub const NO_AUTOCRLF_CONFIG: &str = "core.autocrlf=false";
pub const AUTHOR_NAME_CONFIG: &str = "user.name=aidp";
pub const AUTHOR_EMAIL_CONFIG: &str = "user.email=aidp@localhost";
pub const NO_SIGN_CONFIG: &str = "commit.gpgsign=false";
pub const ALL_FLAG: &str = "-A";
pub const FULL_INDEX_FLAG: &str = "--full-index";
pub const APPLY_ARG: &str = "apply";
pub const PATCH_FAILED_PREFIX: &str = "patch failed: ";
pub const ERROR_PREFIX: &str = "error: ";
pub const PATH_LINE_SEPARATOR: char = ':';
pub const PATH_ERROR_SUFFIXES: [&str; 3] = [
    ": patch does not apply",
    ": already exists in working directory",
    ": does not exist in index",
];

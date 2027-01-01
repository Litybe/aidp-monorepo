//! Git arguments, file names and messages used to run a plan task in an isolated worktree.

pub const ISOLATION_DIR: &str = "iso";
pub const PATCH_EXTENSION: &str = ".patch";
pub const STATE_PATCH_SUFFIX: &str = ".state.patch";
pub const NO_AUTOCRLF_CONFIG: &str = "core.autocrlf=false";
pub const PATH_ERROR_SUFFIXES: [&str; 3] = [
    ": patch does not apply",
    ": already exists in working directory",
    ": does not exist in index",
];

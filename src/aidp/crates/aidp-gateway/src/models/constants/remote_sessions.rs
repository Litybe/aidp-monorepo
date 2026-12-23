//! Limits of the remote-control servers and the repo cloning constants.

pub use aidp_util::names::GIT_DIR;

pub const KEPT_OUTPUT_LINES: usize = 5;
pub const ERROR_LINE_SEPARATOR: &str = "\n";
pub const REMOTE_SESSION_NOT_FOUND: &str = "remote session not found";
pub const SPAWN_ERROR_PREFIX: &str = "cannot start claude remote-control";
pub const REPO_INVALID_MESSAGE: &str = "repo must look like owner/name";
pub const NO_CLONE_ROOT_MESSAGE: &str =
    "no registered project to place the clone beside: register a project first";
pub const CLONE_DESTINATION_EXISTS_MESSAGE: &str =
    "the clone destination already exists and is not a git repository";
pub const REPO_SEPARATOR: char = '/';
pub const REPO_PARENT_SEGMENT: &str = "..";
pub const REPO_EXTRA_CHARS: [char; 2] = ['_', '.'];
pub const REPO_DASH: char = '-';

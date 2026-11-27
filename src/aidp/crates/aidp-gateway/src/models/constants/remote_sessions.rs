//! Arguments, markers and limits of the `claude remote-control` servers and repo cloning.

pub const REMOTE_CONTROL_ARG: &str = "remote-control";
pub const NAME_FLAG: &str = "--name";
pub const URL_SCHEME: &str = "https://";
pub const URL_HOST_MARKER: &str = "claude.ai";
pub const KEPT_OUTPUT_LINES: usize = 5;
pub const ERROR_LINE_SEPARATOR: &str = "\n";
pub const REMOTE_SESSION_NOT_FOUND: &str = "remote session not found";
pub const SPAWN_ERROR_PREFIX: &str = "cannot start claude remote-control";
pub const GIT_DIR: &str = ".git";
pub const REPO_INVALID_MESSAGE: &str = "repo must look like owner/name";
pub const NO_CLONE_ROOT_MESSAGE: &str =
    "no registered project to place the clone beside: register a project first";
pub const CLONE_DESTINATION_EXISTS_MESSAGE: &str =
    "the clone destination already exists and is not a git repository";
pub const REPO_SEPARATOR: char = '/';
pub const REPO_PARENT_SEGMENT: &str = "..";
pub const REPO_EXTRA_CHARS: [char; 2] = ['_', '.'];
pub const REPO_DASH: char = '-';

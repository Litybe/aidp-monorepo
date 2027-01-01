//! Limits of the remote-control servers and the repo cloning constants.

pub use aidp_util::names::GIT_DIR;

/// How often an exit is looked for while the session URL is awaited.
pub const STARTING_EXIT_POLL: std::time::Duration = std::time::Duration::from_millis(15);
/// The same once the URL is known, for the rest of the life of the server.
pub const RUNNING_EXIT_POLL: std::time::Duration = std::time::Duration::from_millis(500);
pub const KEPT_OUTPUT_LINES: usize = 5;
pub const SPAWN_ERROR_PREFIX: &str = "cannot start claude remote-control";
pub const CLONE_DESTINATION_EXISTS_MESSAGE: &str =
    "the clone destination already exists and is not a git repository";
pub const REPO_DASH: char = '-';

//! Program names and arguments of the processes the Claude provider spawns.

pub use aidp_util::programs::CREATE_NO_WINDOW;

/// Environment variable that overrides the `claude` executable.
pub const CLAUDE_BIN_ENV: &str = "AIDP_CLAUDE_BIN";

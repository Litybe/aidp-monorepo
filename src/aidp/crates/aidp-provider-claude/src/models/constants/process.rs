//! Program names and arguments of the processes the Claude provider spawns.

/// Environment variable that overrides the `claude` executable.
pub const CLAUDE_BIN_ENV: &str = "AIDP_CLAUDE_BIN";
/// Windows creation flag that keeps a spawned console process from opening a window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

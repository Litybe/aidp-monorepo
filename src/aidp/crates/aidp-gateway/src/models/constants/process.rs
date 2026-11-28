//! Program names and arguments of the processes the gateway spawns.

/// Environment variable that overrides the `claude` executable.
pub const CLAUDE_BIN_ENV: &str = "AIDP_CLAUDE_BIN";
/// Environment variable that lets a session keep the inherited Anthropic credentials.
pub const ALLOW_API_KEY_ENV: &str = "AIDP_ALLOW_API_KEY";
pub const ALLOW_API_KEY_ENABLED: &str = "1";
pub const ANTHROPIC_API_KEY_ENV: &str = "ANTHROPIC_API_KEY";
pub const ANTHROPIC_AUTH_TOKEN_ENV: &str = "ANTHROPIC_AUTH_TOKEN";
pub const CLAUDE_NOT_FOUND_MESSAGE: &str =
    "claude not found on PATH; set AIDP_CLAUDE_BIN to the claude executable (e.g. .../claude.cmd on Windows)";
pub const CLAUDE_AUTH_STATUS_ARGS: [&str; 2] = ["auth", "status"];
pub const DEFAULT_CWD: &str = ".";
pub const GIT_PROGRAM: &str = "git";
pub const GH_PROGRAM: &str = "gh";
pub const CAT_FILE: &str = "cat-file";
pub const EXISTS_FLAG: &str = "-e";
/// Windows creation flag that keeps a spawned console process from opening a window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

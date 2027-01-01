//! Messages the Antigravity provider reports to its host.

aidp_provider_stdio::cli_messages!("Antigravity", "agy", "conversation id");

pub const INVALID_SESSION_ID: &str =
    aidp_agents::invalid_session_id_message!("antigravity", "conversation id");

pub const NOT_FOUND_MESSAGE: &str =
    "agy not found on PATH; set AIDP_ANTIGRAVITY_BIN to the agy executable (e.g. <dir>\\agy.exe on Windows)";
pub const UNSUPPORTED_DENY_RULES_MESSAGE: &str =
    "the Antigravity provider cannot enforce denied shell commands: remove them or use another provider";
pub const AUTONOMOUS_PROFILE_RULE: &str = "the autonomous deny list (force push, push to main or master, PR merge or close, rm -rf, writes to ~/.aidp, reads of secret and credential files): agy always runs with `--dangerously-skip-permissions`";
pub const ARGUMENTS_MESSAGE_PREFIX: &str = "Antigravity CLI refused its arguments (exit code 2)";
pub const ALLOWED_TOOLS_RULE: &str =
    "the tool allowlist `allowed_tools` (agy runs every tool, permissions are skipped)";
pub const STARTUP_SILENCE_MESSAGE: &str = "Antigravity CLI printed nothing at startup: it is probably waiting for authentication (run `agy` once to sign in)";
pub const FAILED_TURN_MESSAGE: &str = "Antigravity CLI ended without a result";
pub const DENIED_MCP_RULE: &str = "the denied MCP tools `denied_mcp_tools` (agy cannot block them per session: the prompt asks it not to use them)";

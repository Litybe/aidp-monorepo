//! Messages the Hermes provider reports to its host.

aidp_provider_stdio::cli_messages!("Hermes", "hermes", "session id");

pub const INVALID_SESSION_ID: &str =
    aidp_agents::invalid_session_id_message!("hermes", "session id");

pub const NOT_FOUND_MESSAGE: &str =
    "hermes not found on PATH; set AIDP_HERMES_BIN to the hermes executable (e.g. <HERMES_HOME>\\bin\\hermes.exe on Windows)";
pub const UNSUPPORTED_DENY_RULES_MESSAGE: &str =
    "the Hermes provider cannot enforce denied shell commands: remove them or use another provider";
pub const AUTONOMOUS_PROFILE_RULE: &str = "the autonomous deny list (force push, push to main or master, PR merge or close, rm -rf, writes to ~/.aidp, reads of secret and credential files): hermes always runs with `--yolo`";
pub const ARGUMENTS_MESSAGE_PREFIX: &str = "Hermes CLI refused its arguments (exit code 2)";
pub const RESUME_REFUSED_MESSAGE: &str =
    "Hermes CLI refused to resume: a previous turn of this session crashed";
pub const ALLOWED_TOOLS_RULE: &str =
    "the tool allowlist `allowed_tools` (hermes runs every tool, approvals are skipped)";
pub const STARTUP_SILENCE_MESSAGE: &str = "Hermes CLI printed nothing at startup: it is probably waiting for setup (run `hermes` once to configure it)";
pub const FAILED_TURN_MESSAGE: &str = "Hermes CLI ended without a result";
pub const DENIED_MCP_RULE: &str = "the denied MCP tools `denied_mcp_tools` (hermes cannot block them per session: the prompt asks it not to use them)";
pub const ACP_REQUEST_FAILED_PREFIX: &str = "Hermes refused ";
pub const ACP_EXITED_MESSAGE: &str = "Hermes ACP process ended before answering";
pub const ACP_NO_SESSION_MESSAGE: &str = "Hermes ACP opened no session";
pub const ACP_UNKNOWN_QUESTION_MESSAGE: &str = "no pending question with this id";
pub const UNLISTED_CHOICE_MESSAGE: &str =
    "this Hermes question only takes one of its options, not a free answer";

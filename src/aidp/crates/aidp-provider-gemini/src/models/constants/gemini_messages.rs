//! Messages the Gemini provider reports to its host.

aidp_provider_stdio::cli_messages!("Gemini", "gemini", "session id");

pub const INVALID_SESSION_ID: &str =
    aidp_agents::invalid_session_id_message!("gemini", "session id");

pub const NOT_FOUND_MESSAGE: &str =
    "gemini not found on PATH; set AIDP_GEMINI_BIN to the gemini executable (e.g. .../gemini.cmd on Windows)";
pub const UNSUPPORTED_DENY_RULES_MESSAGE: &str =
    "the Gemini provider cannot enforce denied shell commands or denied MCP tools: remove them or use another provider";
pub const AUTONOMOUS_PROFILE_RULE: &str = "the autonomous deny list (force push, push to main or master, PR merge or close, rm -rf, writes to ~/.aidp, reads of secret and credential files)";
pub const PUSH_BRANCH_RULE_PREFIX: &str = "push only to branch ";
pub const AUTHENTICATION_MESSAGE: &str =
    "Gemini CLI is not authenticated: sign in once with `gemini` and set GOOGLE_GENAI_USE_GCA=true in the provider env";
pub const UNTRUSTED_WORKSPACE_MESSAGE: &str =
    "Gemini CLI does not trust this workspace: set GEMINI_CLI_TRUST_WORKSPACE=true in the provider env";
pub const AUTO_MODE_RULE: &str = "permission mode `auto` (a guarded unattended mode Gemini does not have: it would run as `yolo`; choose `bypass` or `accept_edits` explicitly)";
pub const ALLOWED_TOOLS_RULE: &str =
    "the tool allowlist `allowed_tools` (Gemini approves tools by approval mode only)";
pub const STARTUP_SILENCE_MESSAGE: &str = "Gemini CLI printed nothing at startup: it is probably waiting for authentication (run `gemini` once to sign in) or for workspace trust (set GEMINI_CLI_TRUST_WORKSPACE=true in the provider env)";
pub const FAILED_TURN_MESSAGE: &str = "Gemini CLI ended without a result and without any answer";

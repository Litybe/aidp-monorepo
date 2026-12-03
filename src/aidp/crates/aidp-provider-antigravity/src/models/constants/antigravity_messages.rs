//! Messages the Antigravity provider reports to its host.

pub const NOT_FOUND_MESSAGE: &str =
    "agy not found on PATH; set AIDP_ANTIGRAVITY_BIN to the agy executable (e.g. <dir>\\agy.exe on Windows)";
pub const NO_STDOUT_MESSAGE: &str = "no stdout";
pub const UNSUPPORTED_MCP_MESSAGE: &str =
    "the Antigravity provider takes no MCP configuration from aidp (strict mode, servers or a named configuration): remove it or use another provider";
pub const UNSUPPORTED_DENY_RULES_MESSAGE: &str =
    "the Antigravity provider cannot enforce denied shell commands: remove them or use another provider";
pub const UNENFORCED_REFUSAL_HEAD: &str =
    "the Antigravity provider cannot enforce these restrictions: ";
pub const UNENFORCED_REFUSAL_TAIL: &str =
    "; set `unenforced_rules` to `allow` on the provider entry to launch without them";
pub const AUTONOMOUS_PROFILE_RULE: &str = "the autonomous deny list (force push, push to main or master, PR merge or close, rm -rf, writes to ~/.aidp, reads of secret and credential files): agy always runs with `--dangerously-skip-permissions`";
pub const RULE_SEPARATOR: &str = ", ";
pub const IMAGES_UNSUPPORTED_MESSAGE: &str = "the Antigravity provider takes text messages only";
pub const TURN_RUNNING_MESSAGE: &str =
    "the Antigravity CLI is still answering the previous message: wait for its turn to end";
pub const NO_SESSION_MESSAGE: &str =
    "the Antigravity CLI reported no conversation id, so this session cannot be continued: start a new one";
pub const INPUT_CLOSED_MESSAGE: &str = "session input closed";
pub const INVALID_SESSION_ID: &str =
    "cannot resume: stored antigravity conversation id is not a valid identifier";
pub const EXIT_MESSAGE_PREFIX: &str = "Antigravity CLI exited with code";
pub const ARGUMENTS_MESSAGE_PREFIX: &str = "Antigravity CLI refused its arguments (exit code 2)";
pub const NO_EXIT_CODE_MESSAGE: &str = "Antigravity CLI ended without an exit code";
pub const EMPTY_ERROR_MESSAGE: &str = "Antigravity CLI reported an error";
pub const STDERR_LOG_MESSAGE: &str = "agy stderr";
pub const PROMPT_WRITE_LOG_MESSAGE: &str = "cannot write the prompt to agy";
pub const UNENFORCED_LOG_MESSAGE: &str = "agy launch runs with unenforced restrictions";
pub const BUDGET_RULE: &str =
    "the spend cap `max_budget_usd` (the Antigravity CLI reports no cost, so it is never checked)";
pub const ALLOWED_TOOLS_RULE: &str =
    "the tool allowlist `allowed_tools` (agy runs every tool, permissions are skipped)";
pub const MCP_DROPPED_NOTICE: &str = "the Antigravity provider takes no MCP configuration from aidp: the session runs without the `rag` search server";
pub const STARTUP_SILENCE_MESSAGE: &str = "Antigravity CLI printed nothing at startup: it is probably waiting for authentication (run `agy` once to sign in)";
pub const INACTIVITY_MESSAGE: &str =
    "Antigravity CLI stopped answering: no output for too long, the process was killed";
pub const INTERRUPTED_RESULT: &str = "[interrupted by user]";
pub const SESSION_ID_DROPPED_LOG: &str = "agy reported a conversation id that is not a valid identifier: it is ignored and the session cannot be continued";
pub const FAILED_TURN_MESSAGE: &str = "Antigravity CLI ended without a result";
pub const DENIED_MCP_RULE: &str = "the denied MCP tools `denied_mcp_tools` (agy cannot block them per session: the prompt asks it not to use them)";
pub const DENIED_MCP_NOTE_PREFIX: &str = "

Do not use these MCP tools: ";
pub const ALL_TOOLS: &str = "*";
pub const ALL_TOOLS_LABEL: &str = "(all tools)";

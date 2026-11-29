//! Messages the Gemini provider reports to its host.

pub const NOT_FOUND_MESSAGE: &str =
    "gemini not found on PATH; set AIDP_GEMINI_BIN to the gemini executable (e.g. .../gemini.cmd on Windows)";
pub const NO_STDOUT_MESSAGE: &str = "no stdout";
pub const UNSUPPORTED_MCP_MESSAGE: &str =
    "the Gemini provider takes no MCP configuration from aidp (strict mode, servers or a named configuration): remove it or use another provider";
pub const UNSUPPORTED_DENY_RULES_MESSAGE: &str =
    "the Gemini provider cannot enforce denied shell commands or denied MCP tools: remove them or use another provider";
pub const UNENFORCED_REFUSAL_HEAD: &str = "the Gemini provider cannot enforce these restrictions: ";
pub const UNENFORCED_REFUSAL_TAIL: &str =
    "; set `unenforced_rules` to `allow` on the provider entry to launch without them";
pub const UNENFORCED_WARNING_HEAD: &str = "gemini does not enforce: ";
pub const AUTONOMOUS_PROFILE_RULE: &str = "the autonomous deny list (force push, push to main or master, PR merge or close, rm -rf, writes to ~/.aidp, reads of secret and credential files)";
pub const PUSH_BRANCH_RULE_PREFIX: &str = "push only to branch ";
pub const RULE_SEPARATOR: &str = ", ";
pub const IMAGES_UNSUPPORTED_MESSAGE: &str = "the Gemini provider takes text messages only";
pub const TURN_RUNNING_MESSAGE: &str =
    "the Gemini CLI is still answering the previous message: wait for its turn to end";
pub const NO_SESSION_MESSAGE: &str =
    "the Gemini CLI reported no session id, so this session cannot be continued: start a new one";
pub const INPUT_CLOSED_MESSAGE: &str = "session input closed";
pub const INVALID_SESSION_ID: &str =
    "cannot resume: stored gemini session id is not a valid identifier";
pub const AUTHENTICATION_MESSAGE: &str =
    "Gemini CLI is not authenticated: sign in once with `gemini` and set GOOGLE_GENAI_USE_GCA=true in the provider env";
pub const UNTRUSTED_WORKSPACE_MESSAGE: &str =
    "Gemini CLI does not trust this workspace: set GEMINI_CLI_TRUST_WORKSPACE=true in the provider env";
pub const EXIT_MESSAGE_PREFIX: &str = "Gemini CLI exited with code";
pub const NO_EXIT_CODE_MESSAGE: &str = "Gemini CLI ended without an exit code";
pub const EMPTY_ERROR_MESSAGE: &str = "Gemini CLI reported an error";
pub const STDERR_LOG_MESSAGE: &str = "gemini stderr";
pub const PROMPT_WRITE_LOG_MESSAGE: &str = "cannot write the prompt to gemini";
pub const UNENFORCED_LOG_MESSAGE: &str = "gemini launch runs with unenforced restrictions";
pub const AUTO_MODE_RULE: &str = "permission mode `auto` (a guarded unattended mode Gemini does not have: it would run as `yolo`; choose `bypass` or `accept_edits` explicitly)";
pub const BUDGET_RULE: &str =
    "the spend cap `max_budget_usd` (the Gemini CLI reports no cost, so it is never checked)";
pub const ALLOWED_TOOLS_RULE: &str =
    "the tool allowlist `allowed_tools` (Gemini approves tools by approval mode only)";
pub const MCP_DROPPED_NOTICE: &str = "the Gemini provider takes no MCP configuration from aidp: the session runs without the `rag` search server";
pub const STARTUP_SILENCE_MESSAGE: &str = "Gemini CLI printed nothing at startup: it is probably waiting for authentication (run `gemini` once to sign in) or for workspace trust (set GEMINI_CLI_TRUST_WORKSPACE=true in the provider env)";
pub const INACTIVITY_MESSAGE: &str =
    "Gemini CLI stopped answering: no output for too long, the process was killed";
pub const INTERRUPTED_RESULT: &str = "[interrupted by user]";
pub const SESSION_ID_DROPPED_LOG: &str = "gemini reported a session id that is not a valid identifier: it is ignored and the session cannot be continued";
pub const FAILED_TURN_MESSAGE: &str = "Gemini CLI ended without a result and without any answer";

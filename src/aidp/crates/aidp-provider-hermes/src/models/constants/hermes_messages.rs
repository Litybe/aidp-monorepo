//! Messages the Hermes provider reports to its host.

pub const NOT_FOUND_MESSAGE: &str =
    "hermes not found on PATH; set AIDP_HERMES_BIN to the hermes executable (e.g. <HERMES_HOME>\\bin\\hermes.exe on Windows)";
pub const NO_STDOUT_MESSAGE: &str = "no stdout";
pub const UNSUPPORTED_MCP_MESSAGE: &str =
    "the Hermes provider takes no MCP configuration from aidp (strict mode, servers or a named configuration): remove it or use another provider";
pub const UNSUPPORTED_DENY_RULES_MESSAGE: &str =
    "the Hermes provider cannot enforce denied shell commands: remove them or use another provider";
pub const UNENFORCED_REFUSAL_HEAD: &str = "the Hermes provider cannot enforce these restrictions: ";
pub const UNENFORCED_REFUSAL_TAIL: &str =
    "; set `unenforced_rules` to `allow` on the provider entry to launch without them";
pub const AUTONOMOUS_PROFILE_RULE: &str = "the autonomous deny list (force push, push to main or master, PR merge or close, rm -rf, writes to ~/.aidp, reads of secret and credential files): hermes always runs with `--yolo`";
pub const RULE_SEPARATOR: &str = ", ";
pub const IMAGES_UNSUPPORTED_MESSAGE: &str = "the Hermes provider takes text messages only";
pub const TURN_RUNNING_MESSAGE: &str =
    "the Hermes CLI is still answering the previous message: wait for its turn to end";
pub const NO_SESSION_MESSAGE: &str =
    "the Hermes CLI reported no session id, so this session cannot be continued: start a new one";
pub const INPUT_CLOSED_MESSAGE: &str = "session input closed";
pub const INVALID_SESSION_ID: &str =
    "cannot resume: stored hermes session id is not a valid identifier";
pub const EXIT_MESSAGE_PREFIX: &str = "Hermes CLI exited with code";
pub const ARGUMENTS_MESSAGE_PREFIX: &str = "Hermes CLI refused its arguments (exit code 2)";
pub const RESUME_REFUSED_MESSAGE: &str =
    "Hermes CLI refused to resume: a previous turn of this session crashed";
pub const DISCARD_HINT_PREFIX: &str = "; run `hermes sessions discard ";
pub const DISCARD_HINT_SUFFIX: &str = " --yes` to start over";
pub const DISCARD_HINT_NO_ID: &str = "<session id>";
pub const NO_EXIT_CODE_MESSAGE: &str = "Hermes CLI ended without an exit code";
pub const EMPTY_ERROR_MESSAGE: &str = "Hermes CLI reported an error";
pub const STDERR_LOG_MESSAGE: &str = "hermes stderr";
pub const PROMPT_WRITE_LOG_MESSAGE: &str = "cannot write the prompt to hermes";
pub const UNENFORCED_LOG_MESSAGE: &str = "hermes launch runs with unenforced restrictions";
pub const BUDGET_RULE: &str =
    "the spend cap `max_budget_usd` (the Hermes CLI reports no cost, so it is never checked)";
pub const ALLOWED_TOOLS_RULE: &str =
    "the tool allowlist `allowed_tools` (hermes runs every tool, approvals are skipped)";
pub const MCP_DROPPED_NOTICE: &str = "the Hermes provider takes no MCP configuration from aidp: the session runs without the `rag` search server";
pub const STARTUP_SILENCE_MESSAGE: &str = "Hermes CLI printed nothing at startup: it is probably waiting for setup (run `hermes` once to configure it)";
pub const INACTIVITY_MESSAGE: &str =
    "Hermes CLI stopped answering: no output for too long, the process was killed";
pub const INTERRUPTED_RESULT: &str = "[interrupted by user]";
pub const SESSION_ID_DROPPED_LOG: &str = "hermes reported a session id that is not a valid identifier: it is ignored and the session cannot be continued";
pub const FAILED_TURN_MESSAGE: &str = "Hermes CLI ended without a result";
pub const DENIED_MCP_RULE: &str = "the denied MCP tools `denied_mcp_tools` (hermes cannot block them per session: the prompt asks it not to use them)";
pub const DENIED_MCP_NOTE_PREFIX: &str = "

Do not use these MCP tools: ";
pub const ALL_TOOLS: &str = "*";
pub const ALL_TOOLS_LABEL: &str = "(all tools)";
pub const ACP_REQUEST_FAILED_PREFIX: &str = "Hermes refused ";
pub const ACP_EXITED_MESSAGE: &str = "Hermes ACP process ended before answering";
pub const ACP_MODEL_MISMATCH_HEAD: &str = "Hermes runs the model `";
pub const ACP_MODEL_MISMATCH_MIDDLE: &str = "` instead of the requested `";
pub const ACP_MODEL_MISMATCH_TAIL: &str = "`: the provider or model is unknown to it";
pub const ACP_NO_SESSION_MESSAGE: &str = "Hermes ACP opened no session";
pub const ACP_UNKNOWN_QUESTION_MESSAGE: &str = "no pending question with this id";
pub const ACP_MODEL_REPLACED_HEAD: &str = "Hermes replaced model ";
pub const ACP_MODEL_REPLACED_MIDDLE: &str = " with ";

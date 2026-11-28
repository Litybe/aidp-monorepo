//! Command line, messages and stream values of the Gemini CLI provider.

/// Environment variable naming the absolute path of the `gemini` executable.
pub const GEMINI_BIN_ENV: &str = "AIDP_GEMINI_BIN";
pub const NOT_FOUND_MESSAGE: &str =
    "gemini not found on PATH; set AIDP_GEMINI_BIN to the gemini executable (e.g. .../gemini.cmd on Windows)";
pub const OUTPUT_FORMAT_FLAG: &str = "--output-format";
pub const STREAM_JSON: &str = "stream-json";
pub const APPROVAL_MODE_FLAG: &str = "--approval-mode";
pub const MODEL_FLAG: &str = "--model";
pub const RESUME_FLAG: &str = "--resume";
pub const INCLUDE_DIRECTORIES_FLAG: &str = "--include-directories";
pub const DIRECTORY_SEPARATOR: &str = ",";
pub const PERSONA_SEPARATOR: &str = "\n\n";
pub const NO_STDOUT_MESSAGE: &str = "no stdout";
pub const UNSUPPORTED_POLICY_MESSAGE: &str =
    "the Gemini runner supports neither MCP definitions nor deny rules: remove them or use a claude provider";
pub const AUTHENTICATION_MESSAGE: &str =
    "Gemini CLI is not authenticated: sign in once with `gemini` and set GOOGLE_GENAI_USE_GCA=true in the provider env";
pub const EXIT_MESSAGE_PREFIX: &str = "Gemini CLI exited with code";
pub const NO_EXIT_CODE_MESSAGE: &str = "Gemini CLI ended without an exit code";
pub const STDERR_LOG_MESSAGE: &str = "gemini stderr";
pub const PROMPT_WRITE_LOG_MESSAGE: &str = "cannot write the prompt to gemini";
/// Exit code of the Gemini CLI when no authentication is configured.
pub const EXIT_AUTHENTICATION: i32 = 41;
/// Most characters of the Gemini CLI's stderr kept for a failure message.
pub const STDERR_TAIL_CHARS: usize = 1000;
pub const STDERR_READ_BYTES: usize = 4096;
pub const INIT_SUBTYPE: &str = "init";
pub const SUCCESS_SUBTYPE: &str = "success";
pub const ERROR_SUBTYPE: &str = "error";
pub const MESSAGE_SEPARATOR: &str = ": ";
pub const LOG_PREFIX: &str = "gemini";
pub const EMPTY_ERROR_MESSAGE: &str = "Gemini CLI reported an error";
/// Key of a provider entry that lets a launch carrying rules the runner cannot enforce proceed.
pub const UNENFORCED_RULES_KEY: &str = "unenforced_rules";
pub const UNENFORCED_REFUSAL_HEAD: &str = "the Gemini runner cannot enforce these rules: ";
pub const UNENFORCED_REFUSAL_TAIL: &str =
    "; set `unenforced_rules` to `allow` on the provider entry to launch without them";
pub const UNENFORCED_WARNING_HEAD: &str = "does not enforce these rules: ";
pub const PUSH_BRANCH_RULE_PREFIX: &str = "push only to branch ";
pub const RULE_SEPARATOR: &str = ", ";

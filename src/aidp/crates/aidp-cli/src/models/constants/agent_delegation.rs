/// Model tier a delegated agent runs on when none is named.
pub const DEFAULT_TIER: &str = "sonnet";
/// Agent role of a delegated task or a routing preview when none is named.
pub const DEFAULT_ROLE: &str = "executor";
/// Permission mode of a delegated agent when none is named.
pub const DEFAULT_PERMISSION_MODE: &str = "acceptEdits";
/// Longest delegated task, in seconds, when no timeout is named.
pub const DEFAULT_TIMEOUT_SECS: u64 = 1800;
/// Delay between two looks at the delegated process, in milliseconds.
pub const POLL_MS: u64 = 250;
/// Print-mode flag of the claude CLI: one task, read from stdin.
pub const PRINT_FLAG: &str = "-p";
pub const MODEL_FLAG: &str = "--model";
pub const PERMISSION_MODE_FLAG: &str = "--permission-mode";
pub const OUTPUT_FORMAT_FLAG: &str = "--output-format";
/// Output format of a delegated agent: its final reply only.
pub const OUTPUT_FORMAT_TEXT: &str = "text";
pub const PERSONA_FLAG: &str = "--append-system-prompt";
/// Extension of a registered agent file.
pub const AGENT_EXTENSION: &str = "md";
/// Line opening and closing the front matter of a registered agent file.
pub const FRONT_MATTER_FENCE: &str = "---";
/// Characters of a failed agent's output kept in the error message.
pub const FAILURE_TAIL_CHARS: usize = 600;
/// Prefix of the file the reply of a delegated agent is collected in.
pub const REPLY_FILE_PREFIX: &str = "aidp-agent-reply";
/// Approval-mode flag of the gemini CLI.
pub const APPROVAL_MODE_FLAG: &str = "--approval-mode";
/// Separator between the persona and the task of a gemini agent, which has no system-prompt flag.
pub const PERSONA_SEPARATOR: &str = "\n\n";

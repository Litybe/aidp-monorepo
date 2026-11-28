//! Flags and file names of the one-shot `claude -p` completion.

pub const PROMPT_FLAG: &str = "-p";
pub const MODEL_FLAG: &str = "--model";
pub const FLAGS_AFTER_MODEL: [&str; 8] = [
    "--tools",
    "",
    "--no-session-persistence",
    "--strict-mcp-config",
    "--setting-sources",
    "project",
    "--output-format",
    "text",
];
pub const REPLY_FILE: &str = "reply.txt";
pub const POLL_MS: u64 = 500;
pub const NOT_STARTED: &str = "claude not started";
pub const EXITED_WITH: &str = "claude exited with";
pub const DID_NOT_ANSWER: &str = "claude did not answer within";

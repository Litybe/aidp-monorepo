//! Program, flags, environment, exit codes and timeouts of an `agy` launch.

pub use aidp_agents::config::ANTIGRAVITY_PROGRAM;
use aidp_provider_stdio::models::launch_policy::LaunchPolicy;
use std::time::Duration;

use crate::models::constants::antigravity_messages::{
    ALLOWED_TOOLS_RULE, AUTONOMOUS_PROFILE_RULE, BUDGET_RULE, DENIED_MCP_RULE, MCP_DROPPED_NOTICE,
    UNENFORCED_REFUSAL_HEAD, UNENFORCED_REFUSAL_TAIL, UNSUPPORTED_DENY_RULES_MESSAGE,
    UNSUPPORTED_MCP_MESSAGE,
};

/// Environment variable that overrides the `agy` executable.
pub const ANTIGRAVITY_BIN_ENV: &str = "AIDP_ANTIGRAVITY_BIN";
pub const INPUT_FORMAT_FLAG: &str = "--input-format";
pub const OUTPUT_FORMAT_FLAG: &str = "--output-format";
pub const STREAM_JSON: &str = "stream-json";
pub const DISABLE_SLASH_COMMANDS_FLAG: &str = "--disable-slash-commands";
pub const SKIP_PERMISSIONS_FLAG: &str = "--dangerously-skip-permissions";
pub const MODEL_FLAG: &str = "--model";
pub const CONVERSATION_FLAG: &str = "--conversation";
pub const ADD_DIR_FLAG: &str = "--add-dir";
/// Last argument: the single token `-p=` makes the CLI read the prompt from stdin.
pub const PROMPT_FROM_STDIN_FLAG: &str = "-p=";
pub const USER_EVENT: &str = "user";
pub const DISPLAY_NAME: &str = "Antigravity";
/// Exit code of the Antigravity CLI on an argument error.
pub const EXIT_ARGUMENTS: i32 = 2;
/// Name prefixes only a provider entry may set: Antigravity, Gemini and Google account, key and endpoint variables.
pub const RESERVED_ENV_PREFIXES: [&str; 3] = ["AGY_", "GEMINI_", "GOOGLE_"];
/// How long a process may print nothing at startup: an authentication prompt looks like silence.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a process that started may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// What `antigravity` cannot honour at launch.
pub const LAUNCH_POLICY: LaunchPolicy = LaunchPolicy {
    unsupported_mcp: UNSUPPORTED_MCP_MESSAGE,
    unsupported_deny_rules: UNSUPPORTED_DENY_RULES_MESSAGE,
    refusal_head: UNENFORCED_REFUSAL_HEAD,
    refusal_tail: UNENFORCED_REFUSAL_TAIL,
    budget_rule: BUDGET_RULE,
    allowed_tools_rule: ALLOWED_TOOLS_RULE,
    autonomous_rule: AUTONOMOUS_PROFILE_RULE,
    mcp_dropped_notice: MCP_DROPPED_NOTICE,
    auto_mode_rule: None,
    refused_push_branch_prefix: None,
    denied_mcp_note: Some(DENIED_MCP_RULE),
};

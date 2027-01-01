//! Program, flags, environment, exit codes and timeouts of a `gemini` launch.

pub use aidp_agents::config::GEMINI_PROGRAM;
use aidp_provider_stdio::models::launch_policy::LaunchPolicy;
pub use aidp_util::programs::CREATE_NO_WINDOW;
use std::time::Duration;

use crate::models::constants::gemini_messages::{
    ALLOWED_TOOLS_RULE, AUTONOMOUS_PROFILE_RULE, AUTO_MODE_RULE, BUDGET_RULE, MCP_DROPPED_NOTICE,
    PUSH_BRANCH_RULE_PREFIX, UNENFORCED_REFUSAL_HEAD, UNENFORCED_REFUSAL_TAIL,
    UNSUPPORTED_DENY_RULES_MESSAGE, UNSUPPORTED_MCP_MESSAGE,
};

/// Environment variable that overrides the `gemini` executable.
pub const GEMINI_BIN_ENV: &str = "AIDP_GEMINI_BIN";
pub const OUTPUT_FORMAT_FLAG: &str = "--output-format";
pub const STREAM_JSON: &str = "stream-json";
pub const APPROVAL_MODE_FLAG: &str = "--approval-mode";
pub const MODEL_FLAG: &str = "--model";
pub const RESUME_FLAG: &str = "--resume";
pub const INCLUDE_DIRECTORIES_FLAG: &str = "--include-directories";
pub const DIRECTORY_SEPARATOR: &str = ",";
pub const DISPLAY_NAME: &str = "Gemini";
/// Exit code of the Gemini CLI when no authentication is configured.
pub const EXIT_AUTHENTICATION: i32 = 41;
/// Exit code of the Gemini CLI in a workspace it does not trust.
pub const EXIT_UNTRUSTED_WORKSPACE: i32 = 55;
/// Name prefixes only a provider entry may set: Gemini and Google account, key and endpoint variables.
pub const RESERVED_ENV_PREFIXES: [&str; 2] = ["GEMINI_", "GOOGLE_"];
/// How long a process may print nothing at startup: an authentication prompt looks like silence.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a process that started may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// What `gemini` cannot honour at launch.
pub const LAUNCH_POLICY: LaunchPolicy = LaunchPolicy {
    unsupported_mcp: UNSUPPORTED_MCP_MESSAGE,
    unsupported_deny_rules: UNSUPPORTED_DENY_RULES_MESSAGE,
    refusal_head: UNENFORCED_REFUSAL_HEAD,
    refusal_tail: UNENFORCED_REFUSAL_TAIL,
    budget_rule: BUDGET_RULE,
    allowed_tools_rule: ALLOWED_TOOLS_RULE,
    autonomous_rule: AUTONOMOUS_PROFILE_RULE,
    mcp_dropped_notice: MCP_DROPPED_NOTICE,
    auto_mode_rule: Some(AUTO_MODE_RULE),
    refused_push_branch_prefix: Some(PUSH_BRANCH_RULE_PREFIX),
    denied_mcp_note: None,
};

//! Program, flags, environment, exit codes and timeouts of a `hermes` launch.

pub use aidp_agents::config::HERMES_PROGRAM;
use aidp_provider_stdio::models::launch_policy::LaunchPolicy;
pub use aidp_util::env::HERMES_BIN_ENV;
use aidp_util::env::{AUTO_APPROVE_GATES_ENV, RUN_ENV};
use std::time::Duration;

use crate::models::constants::hermes_messages::{
    ALLOWED_TOOLS_RULE, AUTONOMOUS_PROFILE_RULE, BUDGET_RULE, DENIED_MCP_RULE, MCP_DROPPED_NOTICE,
    UNENFORCED_REFUSAL_HEAD, UNENFORCED_REFUSAL_TAIL, UNSUPPORTED_DENY_RULES_MESSAGE,
    UNSUPPORTED_MCP_MESSAGE,
};

pub const CHAT_COMMAND: &str = "chat";
pub const ONESHOT_FLAG: &str = "--oneshot";
/// With `-` the query is read from stdin: nothing is interpreted by a shell.
pub const QUERY_FILE_FLAG: &str = "--query-file";
pub const STDIN_FILE: &str = "-";
pub const FORMAT_FLAG: &str = "--format";
pub const STREAM_JSON: &str = "stream-json";
pub const YOLO_FLAG: &str = "--yolo";
pub const SOURCE_FLAG: &str = "--source";
pub const SOURCE_TOOL: &str = "tool";
pub const MODEL_FLAG: &str = "-m";
/// Tier whose model a launch with no model falls back to when the entry has no catalog.
pub const DEFAULT_MODEL_TIER: &str = "medium";
/// Reasoning effort of one run; hermes chat --help lists its levels.
pub const REASONING_FLAG: &str = "--reasoning";
pub const HERMES_EFFORTS: [&str; 8] = [
    "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
];
pub const RESUME_FLAG: &str = "--resume";
pub const DISPLAY_NAME: &str = "Hermes Agent";
/// Exit code of the CLI on an argument error.
pub const EXIT_ARGUMENTS: i32 = 2;
/// Exit code of `--resume` refused because a previous turn crashed.
pub const EXIT_RESUME_REFUSED: i32 = 3;
/// Name prefixes only a provider entry may set: Hermes home, account, key and endpoint variables.
pub const RESERVED_ENV_PREFIXES: [&str; 1] = ["HERMES_"];
/// Variables that describe one session, never passed to Hermes: a single gateway serves every session
/// with the environment of the launch that started it, so they would reach all the others. The stage
/// prompt states the run and the stage.
pub const SESSION_ENV: [&str; 6] = [
    RUN_ENV,
    "AIDP_STAGE",
    "AIDP_AUTONOMOUS",
    "AIDP_HEADLESS_SESSION",
    "AIDP_ALLOWED_PUSH_BRANCH",
    AUTO_APPROVE_GATES_ENV,
];
/// How long a process may print nothing at startup.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a process that started may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
/// How long a process may take to exit after its input was closed, before it is killed.
pub const CLOSE_GRACE: Duration = Duration::from_secs(10);
/// Longest Hermes session id accepted: `local-` and 64 hex digits fit, with room.
pub const SESSION_ID_MAX_LENGTH: usize = 128;
/// What `hermes` cannot honour at launch.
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

//! Program, flags, environment, exit codes and timeouts of a `hermes` launch.

use std::time::Duration;

pub const HERMES_PROGRAM: &str = "hermes";
/// Environment variable that overrides the `hermes` executable.
pub const HERMES_BIN_ENV: &str = "AIDP_HERMES_BIN";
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
pub const PERSONA_SEPARATOR: &str = "\n\n";
pub const DISPLAY_NAME: &str = "Hermes Agent";
/// Exit code of the CLI on an argument error.
pub const EXIT_ARGUMENTS: i32 = 2;
/// Exit code of `--resume` refused because a previous turn crashed.
pub const EXIT_RESUME_REFUSED: i32 = 3;
/// Most characters of the CLI's stderr kept for a failure message.
pub const STDERR_TAIL_CHARS: usize = 1000;
pub const STDERR_READ_BYTES: usize = 4096;
/// Name prefixes only a provider entry may set: Hermes home, account, key and endpoint variables.
pub const RESERVED_ENV_PREFIXES: [&str; 1] = ["HERMES_"];
/// How long a process may print nothing at startup.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a process that started may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);
/// How long the pump keeps reading after the CLI itself exited, for a grandchild holding stdout.
pub const EXIT_GRACE: Duration = Duration::from_secs(2);
/// How long a process may take to exit after its input was closed, before it is killed.
pub const CLOSE_GRACE: Duration = Duration::from_secs(10);
/// How often the pump looks at the clock and at the child while stdout is quiet.
pub const PUMP_POLL: Duration = Duration::from_millis(100);
/// Longest Hermes session id accepted: `local-` and 64 hex digits fit, with room.
pub const SESSION_ID_MAX_LENGTH: usize = 128;

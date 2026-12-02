//! Program, flags, environment, exit codes and timeouts of an `agy` launch.

use std::time::Duration;

pub const ANTIGRAVITY_PROGRAM: &str = "agy";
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
pub const PERSONA_SEPARATOR: &str = "\n\n";
pub const USER_EVENT: &str = "user";
pub const DISPLAY_NAME: &str = "Antigravity";
/// Exit code of the Antigravity CLI on an argument error.
pub const EXIT_ARGUMENTS: i32 = 2;
/// Most characters of the Antigravity CLI's stderr kept for a failure message.
pub const STDERR_TAIL_CHARS: usize = 1000;
pub const STDERR_READ_BYTES: usize = 4096;
/// Name prefixes only a provider entry may set: Antigravity, Gemini and Google account, key and endpoint variables.
pub const RESERVED_ENV_PREFIXES: [&str; 3] = ["AGY_", "GEMINI_", "GOOGLE_"];
/// How long a process may print nothing at startup: an authentication prompt looks like silence.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a process that started may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// How long the pump keeps reading after the CLI itself exited, for a grandchild holding stdout.
pub const EXIT_GRACE: Duration = Duration::from_secs(2);
/// How often the pump looks at the clock and at the child while stdout is quiet.
pub const PUMP_POLL: Duration = Duration::from_millis(100);

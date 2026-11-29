//! Program, flags, environment, exit codes and timeouts of a `gemini` launch.

use std::time::Duration;

pub const GEMINI_PROGRAM: &str = "gemini";
/// Environment variable that overrides the `gemini` executable.
pub const GEMINI_BIN_ENV: &str = "AIDP_GEMINI_BIN";
pub const OUTPUT_FORMAT_FLAG: &str = "--output-format";
pub const STREAM_JSON: &str = "stream-json";
pub const APPROVAL_MODE_FLAG: &str = "--approval-mode";
pub const MODEL_FLAG: &str = "--model";
pub const RESUME_FLAG: &str = "--resume";
pub const INCLUDE_DIRECTORIES_FLAG: &str = "--include-directories";
pub const DIRECTORY_SEPARATOR: &str = ",";
pub const PERSONA_SEPARATOR: &str = "\n\n";
pub const DISPLAY_NAME: &str = "Gemini";
/// Exit code of the Gemini CLI when no authentication is configured.
pub const EXIT_AUTHENTICATION: i32 = 41;
/// Exit code of the Gemini CLI in a workspace it does not trust.
pub const EXIT_UNTRUSTED_WORKSPACE: i32 = 55;
/// Most characters of the Gemini CLI's stderr kept for a failure message.
pub const STDERR_TAIL_CHARS: usize = 1000;
pub const STDERR_READ_BYTES: usize = 4096;
/// Windows creation flag that keeps a spawned console process from opening a window.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Name prefixes only a provider entry may set: Gemini and Google account, key and endpoint variables.
pub const RESERVED_ENV_PREFIXES: [&str; 2] = ["GEMINI_", "GOOGLE_"];
/// How long a process may print nothing at startup: an authentication prompt looks like silence.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a process that started may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// How long the pump keeps reading after the CLI itself exited, for a grandchild holding stdout.
pub const EXIT_GRACE: Duration = Duration::from_secs(2);
/// How often the pump looks at the clock and at the child while stdout is quiet.
pub const PUMP_POLL: Duration = Duration::from_millis(100);

//! Values every one-prompt child-process provider shares.

use std::time::Duration;

/// How long the pump keeps reading after the CLI itself exited, for a grandchild holding stdout.
pub const EXIT_GRACE: Duration = Duration::from_secs(2);
/// How often the pump looks at the clock and at the child while stdout is quiet.
pub const PUMP_POLL: Duration = Duration::from_millis(100);
/// Most characters of a CLI's stderr kept for a failure message.
pub const STDERR_TAIL_CHARS: usize = 1000;
/// Bytes read from a CLI's stderr at a time.
pub const STDERR_READ_BYTES: usize = 4096;
/// Most bytes of one stderr line held in memory.
pub const STDERR_LINE_BYTES: usize = 64 * 1024;
/// Result of a turn the user interrupted.
pub const INTERRUPTED_RESULT: &str = "[interrupted by user]";
/// How long a provider model-listing command may run before it is killed.
pub const LIST_MODELS_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a message waits for the process of an already reported turn to exit.
pub const FOLLOW_UP_WAIT: Duration = Duration::from_secs(2);
/// Between a message and its detail.
pub const MESSAGE_SEPARATOR: &str = ": ";
/// Output and input format of the CLIs that stream one JSON event per line.
pub const STREAM_JSON: &str = "stream-json";
/// How long a process may print nothing at startup.
pub const STARTUP_TIMEOUT: Duration = Duration::from_secs(180);
/// How long a started process of a one-shot CLI may stay silent before its turn is failed.
pub const INACTIVITY_TIMEOUT: Duration = Duration::from_secs(30 * 60);

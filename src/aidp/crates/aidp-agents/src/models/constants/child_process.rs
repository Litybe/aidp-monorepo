//! What every provider driving a child process shares.

use std::time::Duration;

/// How often a session polls its child for an exit.
pub const CHILD_EXIT_POLL_INTERVAL: Duration = Duration::from_millis(100);
/// Separates a persona from the message it precedes.
pub const PERSONA_SEPARATOR: &str = "\n\n";
/// Reported when a spawned CLI has no stdout pipe.
pub const NO_STDOUT_MESSAGE: &str = "no stdout";
/// Reported when a message is sent to a session whose input is closed.
pub const INPUT_CLOSED_MESSAGE: &str = "session input closed";
/// How long a usage probe of a CLI may run.
pub const USAGE_TIMEOUT: Duration = Duration::from_secs(20);
/// Longest error line a usage probe reports.
pub const MAX_ERROR_CHARS: usize = 200;

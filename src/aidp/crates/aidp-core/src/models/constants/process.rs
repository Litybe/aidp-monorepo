//! Messages and limits of the process-runner port.

use std::time::Duration;

/// How long `output` waits for a child unless its spec says otherwise: above any clone or push.
pub const DEFAULT_PROCESS_TIMEOUT: Duration = Duration::from_secs(60 * 60);

/// Error text when a test reaches the runner of the system.
pub const LAUNCH_IN_TEST_REFUSED: &str = "a test may not start a program, mock the runner";

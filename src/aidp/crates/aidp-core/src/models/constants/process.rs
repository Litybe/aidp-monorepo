//! Messages used by the process-runner port.

pub const SCRIPTED_RUNNER_POISONED: &str = "ScriptedProcessRunner mutex must not be poisoned";
/// Error text when a test reaches the runner of the system.
pub const LAUNCH_IN_TEST_REFUSED: &str = "a test may not start a program, mock the runner";

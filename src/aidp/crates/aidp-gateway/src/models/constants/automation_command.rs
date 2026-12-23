//! Constants of the command action of an automation.

/// Default timeout of a command action, in seconds.
pub const DEFAULT_TIMEOUT_SECONDS: u64 = 600;
/// Number of trailing characters of the combined output kept in the run note.
pub const OUTPUT_TAIL_CHARS: usize = 2000;
/// Environment variable carrying the automation id.
pub const ENV_AUTOMATION_ID: &str = "AIDP_AUTOMATION_ID";
/// Environment variable carrying the run id.
pub const ENV_AUTOMATION_RUN_ID: &str = "AIDP_AUTOMATION_RUN_ID";
/// Environment variable carrying the trigger context as JSON.
pub const ENV_AUTOMATION_CONTEXT: &str = "AIDP_AUTOMATION_CONTEXT";
/// Error of a command action without a program.
pub const PROGRAM_REQUIRED: &str = "command program is required";
/// Longest context, in characters, still exported as `AIDP_AUTOMATION_CONTEXT`.
pub const MAX_CONTEXT_ENV_CHARS: usize = 8000;

/// Error of a command that exited with a non-zero code.
pub fn exit_code_error(code: i32) -> String {
    format!("exit code {code}")
}

/// Error of a command killed after its timeout.
pub fn timeout_error(seconds: u64) -> String {
    format!("timed out after {seconds}s")
}

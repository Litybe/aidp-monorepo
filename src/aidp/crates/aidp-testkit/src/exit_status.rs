//! An `ExitStatus` built from an exit code.

use std::process::ExitStatus;

/// The status of a process that exited with `code`.
pub fn exit_status(code: i32) -> ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(code << 8)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(code as u32)
    }
}

#[cfg(test)]
#[path = "../tests/unit/exit_status_tests.rs"]
mod tests;

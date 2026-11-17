use std::process::Command;

/// Builds a command that never opens a console window on Windows.
pub fn command(program: &str) -> Command {
    let mut c = Command::new(program);
    no_window(&mut c);
    c
}

/// Hides the console window of a command on Windows; no-op elsewhere.
#[cfg(windows)]
pub fn no_window(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    c.creation_flags(CREATE_NO_WINDOW);
}

/// Creates the process suspended (no window, as `no_window`); it must be resumed with
/// `process_handle::resume_main_thread`. Windows only.
#[cfg(windows)]
pub fn suspended(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    c.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
}

/// No-op elsewhere.
#[cfg(not(windows))]
pub fn suspended(_c: &mut Command) {}

/// Hides the console window of a command on Windows; no-op elsewhere.
#[cfg(not(windows))]
pub fn no_window(_c: &mut Command) {}

/// Executable file name with the platform suffix.
pub fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

/// Program name of a build tool: `npm` is `npm.cmd` on Windows.
pub fn tool(name: &str) -> String {
    if cfg!(windows) {
        crate::spec::windows_program(name)
    } else {
        name.to_string()
    }
}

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

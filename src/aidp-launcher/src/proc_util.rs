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

/// Builds a shell command line (`cmd /C` on Windows, `sh -c` elsewhere).
pub fn shell(line: &str) -> Command {
    #[cfg(windows)]
    {
        let mut c = command("cmd");
        c.args(["/C", line]);
        c
    }
    #[cfg(not(windows))]
    {
        let mut c = command("sh");
        c.args(["-c", line]);
        c
    }
}

/// Kills a process and its children. Returns true on success.
pub fn kill_tree(pid: u32) -> bool {
    #[cfg(windows)]
    let mut c = {
        let mut c = command("taskkill");
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        c
    };
    #[cfg(not(windows))]
    let mut c = {
        let mut c = command("kill");
        c.arg(pid.to_string());
        c
    };
    c.output().map(|o| o.status.success()).unwrap_or(false)
}

/// Tells whether a process id is alive.
pub fn pid_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        let out = command("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .any(|t| t == pid.to_string()),
            Err(_) => false,
        }
    }
    #[cfg(not(windows))]
    {
        command("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

/// Tells whether a process with the given image name is running.
pub fn name_running(name: &str) -> bool {
    #[cfg(windows)]
    {
        let exe = format!("{name}.exe");
        command("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {exe}"), "/NH"])
            .output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains(&exe.to_lowercase())
            })
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        command("pgrep")
            .args(["-x", name])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

/// Kills every process with the given image name.
pub fn kill_by_name(name: &str) {
    #[cfg(windows)]
    {
        let _ = command("taskkill")
            .args(["/IM", &format!("{name}.exe"), "/F"])
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = command("pkill").args(["-x", name]).output();
    }
}

/// Executable file name with the platform suffix.
pub fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

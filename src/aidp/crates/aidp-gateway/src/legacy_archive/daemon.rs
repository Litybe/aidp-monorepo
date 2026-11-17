//! Cheap detection of a daemon running against a state directory: its pid file.

use crate::models::constants::legacy_archive::DAEMON_PID_FILE;
use anyhow::bail;
use std::path::Path;

/// Fails when `<state_dir>/daemon.pid` names a live process.
pub fn ensure_stopped(state_dir: &Path) -> anyhow::Result<()> {
    let file = state_dir.join(DAEMON_PID_FILE);
    let Ok(text) = std::fs::read_to_string(&file) else {
        return Ok(());
    };
    let Ok(pid) = text.trim().trim_start_matches('\u{feff}').parse::<u32>() else {
        return Ok(());
    };
    if is_alive(pid) {
        bail!(
            "the daemon (pid {pid}, {}) is running against {}: stop it first",
            file.display(),
            state_dir.display()
        );
    }
    Ok(())
}

#[cfg(windows)]
fn is_alive(pid: u32) -> bool {
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains(&format!("\"{pid}\"")))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn is_alive(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

//! Brings the Unity editor open on a workspace to the foreground and answers its dialogs.
//! The win32 calls live in an embedded PowerShell script (`unsafe` is forbidden in the workspace).

use crate::models::constants::focus::*;
use crate::models::UnityFocusReport;
use aidp_core::models::constants::settings_programs::PROGRAM_POWERSHELL_EXE;
use aidp_core::process_runner::ProcessSpec;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Runs the embedded script on the editor of `workspace` and reads its verdict.
pub fn focus_editor(workspace: &Path) -> UnityFocusReport {
    match run_script(workspace) {
        Ok(stdout) => parse(&stdout),
        Err(error) => UnityFocusReport {
            message: format!("focus script failed: {error}"),
            ..UnityFocusReport::default()
        },
    }
}

fn run_script(workspace: &Path) -> std::io::Result<String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let script = std::env::temp_dir().join(format!(
        "{FOCUS_SCRIPT_PREFIX}-{}-{nanos}.{FOCUS_SCRIPT_EXTENSION}",
        std::process::id()
    ));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&script)?
        .write_all(FOCUS_SCRIPT.as_bytes())?;
    let result = run_file(&script, workspace);
    let _ = std::fs::remove_file(&script);
    result
}

fn run_file(script: &Path, workspace: &Path) -> std::io::Result<String> {
    let log = FOCUS_LOG
        .iter()
        .fold(workspace.to_path_buf(), |path: PathBuf, part| {
            path.join(part)
        });
    let mut spec = ProcessSpec::new(PROGRAM_POWERSHELL_EXE)
        .args(POWERSHELL_ARGS)
        .arg(POWERSHELL_FILE_FLAG)
        .arg(script.to_string_lossy())
        .arg(POWERSHELL_PROJECT_FLAG)
        .arg(workspace.to_string_lossy())
        .arg(POWERSHELL_LOG_FLAG)
        .arg(log.to_string_lossy());
    spec.timeout = Some(FOCUS_TIMEOUT);
    let output = aidp_core::host_runner::current().output(&spec)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Reads the script's lines: `FOCUS=True|False`, `ABSENT`, `NOWINDOW` and the dialog lines.
pub fn parse(stdout: &str) -> UnityFocusReport {
    let mut report = UnityFocusReport {
        editor_found: true,
        ..UnityFocusReport::default()
    };
    for line in stdout.lines().map(str::trim) {
        if line == FOCUS_ABSENT {
            report.editor_found = false;
            report.message = MESSAGE_FOCUS_ABSENT.to_string();
        } else if line == FOCUS_NO_WINDOW {
            report.editor_found = false;
            report.message = MESSAGE_FOCUS_NO_WINDOW.to_string();
        } else if let Some(result) = line.strip_prefix(FOCUS_RESULT_PREFIX) {
            report.focused = line == FOCUS_RESULT_OK;
            if report.message.is_empty() {
                report.message = format!("focus {}", result.to_lowercase());
            }
        } else if FOCUS_DIALOG_PREFIXES
            .iter()
            .any(|prefix| line.starts_with(prefix))
        {
            report.dialogs.push(line.to_string());
        }
    }
    report
}

#[cfg(test)]
#[path = "../tests/unit/focus_tests.rs"]
mod tests;

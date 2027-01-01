//! Names of the focus script: its file, arguments and the lines it prints.

use aidp_core::models::constants::process_tree::POWERSHELL_FLAGS;
use std::time::Duration;

/// The PowerShell script that brings the editor to the foreground, embedded in the binary.
pub const FOCUS_SCRIPT: &str = include_str!("../../../assets/unity-focus.ps1");
pub const FOCUS_SCRIPT_PREFIX: &str = "aidp-unity-focus";
pub const FOCUS_SCRIPT_EXTENSION: &str = "ps1";
pub const FOCUS_LOG: [&str; 3] = [".aidp", "editor", "focus.log"];
pub const POWERSHELL_ARGS: [&str; 4] = [
    POWERSHELL_FLAGS[0],
    POWERSHELL_FLAGS[1],
    "-ExecutionPolicy",
    "Bypass",
];
pub const POWERSHELL_FILE_FLAG: &str = "-File";
pub const POWERSHELL_PROJECT_FLAG: &str = "-Project";
pub const POWERSHELL_LOG_FLAG: &str = "-LogFile";
/// How long the focus script may run.
pub const FOCUS_TIMEOUT: Duration = Duration::from_secs(2 * 60);
pub const FOCUS_RESULT_OK: &str = "FOCUS=True";
pub const FOCUS_RESULT_PREFIX: &str = "FOCUS=";
pub const FOCUS_ABSENT: &str = "ABSENT";
pub const FOCUS_NO_WINDOW: &str = "NOWINDOW";
pub const FOCUS_DIALOG_PREFIXES: [&str; 2] = ["DIALOG ", "WIN32DIALOG "];
pub const MESSAGE_FOCUS_ABSENT: &str = "no Unity editor open on the workspace";
pub const MESSAGE_FOCUS_NO_WINDOW: &str = "the Unity editor has no main window";

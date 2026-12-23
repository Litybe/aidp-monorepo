//! Names the editor process listing and the project status read.

pub use aidp_util::programs::CREATE_NO_WINDOW;
use std::time::Duration;

/// How long a process listing is reused.
pub const PROCESS_CACHE_TTL: Duration = Duration::from_secs(5);
pub const PROJECT_PATH_FLAG: &str = "-projectpath";
pub const PLAYTEST_RESULTS: [&str; 3] = [".aidp", "playtest", "results"];
pub const FIELD_PROCESS_ID: &str = "ProcessId";
pub const FIELD_COMMAND_LINE: &str = "CommandLine";
pub const FIELD_FINISHED_AT: &str = "finishedAt";
pub const UNITY_PROCESS_NAME: &str = "unity";
pub const PS_PROGRAM: &str = "ps";
pub const PS_ARGS: [&str; 2] = ["-eo", "pid=,args="];
pub const CIM_SCRIPT: &str = "Get-CimInstance Win32_Process -Filter \"Name='Unity.exe'\" | \
     Select-Object ProcessId,CommandLine | ConvertTo-Json -Compress";
pub const POWERSHELL_CIM_ARGS: [&str; 3] = ["-NoProfile", "-NonInteractive", "-Command"];
pub const LISTING_FAILED: &str = "unity process listing failed";

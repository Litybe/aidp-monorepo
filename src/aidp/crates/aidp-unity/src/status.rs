//! Unity status of a project: the editor process, the lock, the latest compile and playtest results.

use crate::models::constants::bridge::JSON_EXTENSION;
use crate::models::constants::captures::{FIELD_ID, FIELD_PASSED};
use crate::models::constants::ready::{COMPILE_RESULTS_DIR, HEARTBEAT_FILE};
use crate::models::constants::status::*;
use crate::ready::join_parts;
use serde_json::{json, Value};
use std::path::Path;
use std::time::SystemTime;

pub use crate::models::constants::status::PROCESS_CACHE_TTL;
pub use crate::models::{ResourceHolder, UnityProcess};

/// The Unity editor processes of the machine.
pub trait ProcessSource: Send + Sync {
    fn unity_processes(&self) -> Vec<UnityProcess>;
}

/// Lists processes through the operating system: PowerShell CIM on Windows, `ps` elsewhere.
pub struct SystemProcesses;

impl ProcessSource for SystemProcesses {
    fn unity_processes(&self) -> Vec<UnityProcess> {
        system_processes()
    }
}

#[cfg(windows)]
fn system_processes() -> Vec<UnityProcess> {
    use aidp_core::models::constants::settings_programs::PROGRAM_POWERSHELL;
    use std::os::windows::process::CommandExt;
    let output =
        aidp_core::process_runner::refuse_in_tests(PROGRAM_POWERSHELL.as_ref()).and_then(|()| {
            std::process::Command::new(aidp_core::program::configured_now(PROGRAM_POWERSHELL))
                .args(POWERSHELL_CIM_ARGS)
                .arg(CIM_SCRIPT)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        });
    match output {
        Ok(output) => parse_cim_json(&String::from_utf8_lossy(&output.stdout)),
        Err(error) => {
            tracing::warn!(%error, "{LISTING_FAILED}");
            Vec::new()
        }
    }
}

#[cfg(not(windows))]
fn system_processes() -> Vec<UnityProcess> {
    let output = aidp_core::process_runner::refuse_in_tests(PS_PROGRAM.as_ref()).and_then(|()| {
        std::process::Command::new(PS_PROGRAM)
            .args(PS_ARGS)
            .output()
    });
    match output {
        Ok(output) => parse_ps(&String::from_utf8_lossy(&output.stdout)),
        Err(error) => {
            tracing::warn!(%error, "{LISTING_FAILED}");
            Vec::new()
        }
    }
}

/// `ConvertTo-Json` output of `Win32_Process`: nothing, one object or an array of objects.
pub fn parse_cim_json(text: &str) -> Vec<UnityProcess> {
    let Ok(value) = serde_json::from_str::<Value>(text.trim()) else {
        return Vec::new();
    };
    let items = match value {
        Value::Array(items) => items,
        object @ Value::Object(_) => vec![object],
        _ => Vec::new(),
    };
    items
        .iter()
        .filter_map(|item| {
            Some(UnityProcess {
                pid: u32::try_from(item.get(FIELD_PROCESS_ID)?.as_u64()?).ok()?,
                command_line: item.get(FIELD_COMMAND_LINE)?.as_str()?.to_string(),
            })
        })
        .collect()
}

/// `ps -eo pid=,args=` lines whose command is a Unity editor.
pub fn parse_ps(text: &str) -> Vec<UnityProcess> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let (pid, command) = line.split_once(char::is_whitespace)?;
            let program = command.split_whitespace().next()?;
            let name = program.rsplit('/').next().unwrap_or(program);
            if !name.eq_ignore_ascii_case(UNITY_PROCESS_NAME) {
                return None;
            }
            Some(UnityProcess {
                pid: pid.parse().ok()?,
                command_line: command.trim().to_string(),
            })
        })
        .collect()
}

/// Case and separators ignored: `D:\Foo\Bar\` and `d:/foo/bar` compare equal.
pub fn normalize_path(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// The value of `-projectPath` in a command line, quoted or not.
pub fn project_path_of(command_line: &str) -> Option<String> {
    let lowered = command_line.to_lowercase();
    let start = lowered.find(PROJECT_PATH_FLAG)? + PROJECT_PATH_FLAG.len();
    let rest = command_line[start..].trim_start();
    if let Some(quoted) = rest.strip_prefix('"') {
        return quoted.split('"').next().map(str::to_string);
    }
    rest.split_whitespace().next().map(str::to_string)
}

/// The editor whose `-projectPath` is `project_path`.
pub fn find_editor<'a>(
    processes: &'a [UnityProcess],
    project_path: &str,
) -> Option<&'a UnityProcess> {
    let wanted = normalize_path(project_path);
    processes.iter().find(|process| {
        project_path_of(&process.command_line).is_some_and(|path| normalize_path(&path) == wanted)
    })
}

/// The most recently written readable JSON file of `dir` with its write time.
fn newest_json(dir: &Path) -> Option<(Value, SystemTime)> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|ext| ext == JSON_EXTENSION)
        })
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?.modified().ok()?)))
        .collect();
    files.sort_by_key(|(_, modified)| std::cmp::Reverse(*modified));
    files.into_iter().find_map(|(path, modified)| {
        let text = aidp_core::text::read_text_lenient(path).ok()?;
        Some((serde_json::from_str(&text).ok()?, modified))
    })
}

/// The folder of the playtest results; each scenario keeps its captures in `<id>/` beside `<id>.json`.
pub fn playtest_results_dir(project: &Path) -> std::path::PathBuf {
    join_parts(project, &PLAYTEST_RESULTS)
}

fn iso(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// The latest compile gate result (C1) as written, `null` when there is none.
pub fn last_compile(project: &Path) -> Value {
    newest_json(&join_parts(project, &COMPILE_RESULTS_DIR)).map_or(Value::Null, |(value, _)| value)
}

/// `{ id, passed, finishedAt }` of the latest playtest result (C2), `null` when there is none.
/// `finishedAt` is the result's own field, else the time the file was written.
pub fn last_playtest(project: &Path) -> Value {
    let Some((value, modified)) = newest_json(&join_parts(project, &PLAYTEST_RESULTS)) else {
        return Value::Null;
    };
    json!({
        FIELD_ID: value.get(FIELD_ID).cloned().unwrap_or(Value::Null),
        FIELD_PASSED: value.get(FIELD_PASSED).cloned().unwrap_or(Value::Null),
        FIELD_FINISHED_AT: value
            .get(FIELD_FINISHED_AT)
            .and_then(Value::as_str)
            .map_or_else(|| iso(modified), str::to_string),
    })
}

/// The editor's last heartbeat (`.aidp/editor/heartbeat.json`, written by the playtest package every
/// two seconds) as written, `null` when there is none. A reader compares `at` with `staleAfterSeconds`.
pub fn last_heartbeat(project: &Path) -> Value {
    let path = join_parts(project, &HEARTBEAT_FILE);
    aidp_core::text::read_text_lenient(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

/// The body of `GET /api/unity/status` for the project at `project_path`.
pub fn status(
    project_id: &str,
    project_path: &str,
    processes: &[UnityProcess],
    holder: Option<&ResourceHolder>,
    waiting: &[String],
) -> Value {
    let editor = find_editor(processes, project_path);
    let project = Path::new(project_path);
    json!({
        "project": project_id,
        "editor": {
            "running": editor.is_some(),
            "pid": editor.map(|process| process.pid),
            "projectPath": project_path,
            "heartbeat": last_heartbeat(project),
        },
        "lock": {
            "held": holder.is_some(),
            "holder": holder,
            "waiting": waiting,
        },
        "lastCompile": last_compile(project),
        "lastPlaytest": last_playtest(project),
    })
}

#[cfg(test)]
#[path = "../tests/unit/status_tests.rs"]
mod tests;

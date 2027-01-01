//! Unity status of a project: the editor process, the lock, the latest compile and playtest results.

use crate::bridge_file::read_json;
use crate::models::constants::bridge::JSON_EXTENSION;
use crate::models::constants::ready::{COMPILE_RESULTS_DIR, HEARTBEAT_FILE};
use crate::models::constants::status::*;
use aidp_api_types::models::unity_editor::UnityEditor;
use aidp_api_types::models::unity_lock::UnityLock;
use aidp_api_types::models::unity_playtest::UnityPlaytest;
use aidp_api_types::models::unity_status::UnityStatus;
use aidp_core::process_runner::ProcessSpec;
use aidp_util::join_parts::join_parts;
use aidp_util::paths::path_key;
use serde_json::Value;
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
    use aidp_core::models::constants::process_tree::POWERSHELL_FLAGS;
    use aidp_core::models::constants::settings_programs::PROGRAM_POWERSHELL;
    let spec = ProcessSpec::new(PROGRAM_POWERSHELL)
        .args(POWERSHELL_FLAGS)
        .arg(CIM_SCRIPT);
    listed(spec, parse_cim_json)
}

#[cfg(not(windows))]
fn system_processes() -> Vec<UnityProcess> {
    listed(ProcessSpec::new(PS_PROGRAM).args(PS_ARGS), parse_ps)
}

fn listed(mut spec: ProcessSpec, parse: fn(&str) -> Vec<UnityProcess>) -> Vec<UnityProcess> {
    spec.timeout = Some(LISTING_TIMEOUT);
    match aidp_core::host_runner::current().output(&spec) {
        Ok(output) => parse(&String::from_utf8_lossy(&output.stdout)),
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
    let wanted = path_key(project_path.trim());
    processes.iter().find(|process| {
        project_path_of(&process.command_line).is_some_and(|path| path_key(path.trim()) == wanted)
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
    files
        .into_iter()
        .find_map(|(path, modified)| Some((read_json(&path)?, modified)))
}

/// The folder of the playtest results; each scenario keeps its captures in `<id>/` beside `<id>.json`.
pub fn playtest_results_dir(project: &Path) -> std::path::PathBuf {
    join_parts(project, &PLAYTEST_RESULTS)
}

/// The latest compile gate result (C1) as written, `null` when there is none.
pub fn last_compile(project: &Path) -> Value {
    newest_json(&join_parts(project, &COMPILE_RESULTS_DIR)).map_or(Value::Null, |(value, _)| value)
}

/// `{ id, passed, finishedAt }` of the latest playtest result (C2), `null` when there is none.
/// `finishedAt` is the result's own field, else the time the file was written.
pub fn last_playtest(project: &Path) -> Value {
    serde_json::to_value(latest_playtest(project)).unwrap_or_default()
}

pub(crate) fn latest_playtest(project: &Path) -> Option<UnityPlaytest> {
    let (value, modified) = newest_json(&join_parts(project, &PLAYTEST_RESULTS))?;
    Some(UnityPlaytest {
        id: value.get("id").cloned().unwrap_or_default(),
        passed: value.get("passed").cloned().unwrap_or_default(),
        finished_at: value
            .get(FIELD_FINISHED_AT)
            .and_then(Value::as_str)
            .map_or_else(
                || aidp_util::time::iso_millis(modified.into()),
                str::to_string,
            ),
    })
}

/// The editor's last heartbeat (`.aidp/editor/heartbeat.json`, written by the playtest package every
/// two seconds) as written, `null` when there is none. A reader compares `at` with `staleAfterSeconds`.
pub fn last_heartbeat(project: &Path) -> Value {
    read_json(&join_parts(project, &HEARTBEAT_FILE)).unwrap_or(Value::Null)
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
    let body = UnityStatus {
        project: project_id.to_string(),
        editor: UnityEditor {
            running: editor.is_some(),
            pid: editor.map(|process| process.pid),
            project_path: project_path.to_string(),
            heartbeat: last_heartbeat(project),
        },
        lock: UnityLock {
            held: holder.is_some(),
            holder: holder.and_then(|holder| serde_json::to_value(holder).ok()),
            waiting: waiting.to_vec(),
        },
        last_compile: last_compile(project),
        last_playtest: latest_playtest(project),
    };
    serde_json::to_value(body).unwrap_or_default()
}

#[cfg(test)]
#[path = "../tests/unit/status_tests.rs"]
mod tests;

//! One compile gate of the Unity editor open on a workspace, through the file bridge.
//! A silent editor is reported as `blocked` with its last heartbeat, never as an error.

use crate::bridge_file::{read_json, unique_id, write_atomic};
use crate::focus::focus_editor;
use crate::models::constants::bridge::{EMPTY_REQUEST_BODY, JSON_EXTENSION};
use crate::models::constants::ready::{COMPILE_REQUESTS_DIR, COMPILE_RESULTS_DIR, HEARTBEAT_FILE};
use crate::models::constants::refresh::*;
use crate::models::{Heartbeat, RefreshEnvironment, UnityRefreshReport};
use crate::project::is_unity_project;
use crate::ready::join_parts;
use crate::status::{find_editor, SystemProcesses};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Runs the gate against the real clock and the system processes.
pub fn refresh_editor(
    workspace: &Path,
    timeout_seconds: u64,
    wait_multiplier: u32,
) -> UnityRefreshReport {
    let multiplier = wait_multiplier.max(1);
    let environment = RefreshEnvironment {
        processes: &SystemProcesses,
        timeout: Duration::from_secs(timeout_seconds * u64::from(multiplier)),
        poll: Duration::from_millis(POLL_INTERVAL_MILLIS),
        wait_multiplier: i64::from(multiplier),
        focus: cfg!(windows),
    };
    run(workspace, &environment)
}

/// Runs the gate and builds its report.
pub fn run(workspace: &Path, environment: &RefreshEnvironment<'_>) -> UnityRefreshReport {
    if !is_unity_project(workspace) {
        return skipped(REASON_NOT_UNITY_PROJECT, MESSAGE_NOT_UNITY_PROJECT);
    }
    let processes = environment.processes.unity_processes();
    if find_editor(&processes, &workspace.to_string_lossy()).is_none() {
        return skipped(REASON_EDITOR_CLOSED, MESSAGE_EDITOR_CLOSED);
    }

    let focused = environment.focus.then(|| focus_editor(workspace).focused);

    let request_id = unique_id(REQUEST_ID_PREFIX);
    if let Err(error) = write_request(workspace, &request_id) {
        return UnityRefreshReport {
            request_id: Some(request_id),
            blocked: true,
            focused,
            message: format!("{BLOCKED_UNITY_EDITOR}: cannot write the compile request: {error}"),
            ..UnityRefreshReport::default()
        };
    }

    let started = Instant::now();
    let result_path = result_file(workspace, &request_id);
    loop {
        if let Some(result) = read_json::<Value>(&result_path) {
            return UnityRefreshReport {
                focused,
                ..from_result(request_id, &result)
            };
        }
        let heartbeat = read_json::<Value>(&heartbeat_file(workspace)).unwrap_or(Value::Null);
        if let Some(age) =
            stale_heartbeat_age_scaled(&heartbeat, chrono::Utc::now(), environment.wait_multiplier)
        {
            return UnityRefreshReport {
                focused,
                ..blocked(
                    request_id,
                    format!(
                        "{BLOCKED_UNITY_EDITOR}: the editor heartbeat is {age} s old, its main thread is stuck (dialog box or freeze)"
                    ),
                    heartbeat,
                )
            };
        }
        if started.elapsed() >= environment.timeout {
            return UnityRefreshReport {
                focused,
                ..blocked(
                    request_id,
                    format!(
                        "{BLOCKED_UNITY_EDITOR}: no compile result after {} s",
                        environment.timeout.as_secs()
                    ),
                    heartbeat,
                )
            };
        }
        std::thread::sleep(environment.poll);
    }
}

fn skipped(reason: &str, message: &str) -> UnityRefreshReport {
    UnityRefreshReport {
        skipped: true,
        reason: Some(reason.to_string()),
        message: message.to_string(),
        ..UnityRefreshReport::default()
    }
}

fn blocked(request_id: String, message: String, heartbeat: Value) -> UnityRefreshReport {
    UnityRefreshReport {
        request_id: Some(request_id),
        blocked: true,
        message,
        heartbeat,
        ..UnityRefreshReport::default()
    }
}

/// The report of a compile result the package wrote (`ok`, `errors`, `warnings`, `durationMs`).
pub fn from_result(request_id: String, result: &Value) -> UnityRefreshReport {
    let ok = result
        .get(RESULT_FIELD_OK)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let errors = result
        .get(RESULT_FIELD_ERRORS)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let message = if ok {
        MESSAGE_GATE_OK.to_string()
    } else {
        format!("{MESSAGE_GATE_FAILED}: {} error(s)", errors.len())
    };
    UnityRefreshReport {
        request_id: Some(request_id),
        ok,
        errors,
        warnings: result
            .get(RESULT_FIELD_WARNINGS)
            .and_then(Value::as_u64)
            .unwrap_or(0),
        duration_ms: result
            .get(RESULT_FIELD_DURATION_MS)
            .and_then(Value::as_u64)
            .unwrap_or(0),
        message,
        ..UnityRefreshReport::default()
    }
}

/// Seconds the heartbeat has been silent when that silence means a stuck editor, limits times
/// `multiplier`. `None` for a live heartbeat or no heartbeat at all.
pub fn stale_heartbeat_age_scaled(
    heartbeat: &Value,
    now: chrono::DateTime<chrono::Utc>,
    multiplier: i64,
) -> Option<i64> {
    let beat: Heartbeat = serde_json::from_value(heartbeat.clone()).ok()?;
    let at = chrono::DateTime::parse_from_rfc3339(beat.at.as_deref()?).ok()?;
    let age = now.signed_duration_since(at).num_seconds();
    let reloading = beat.state.as_deref() == Some(HEARTBEAT_STATE_RELOADING);
    let limit = if reloading {
        HEARTBEAT_RELOAD_STALE_SECONDS
    } else {
        HEARTBEAT_STALE_SECONDS
    };
    (age > limit * multiplier).then_some(age)
}

pub fn request_file(workspace: &Path, request_id: &str) -> PathBuf {
    join_parts(workspace, &COMPILE_REQUESTS_DIR).join(format!("{request_id}.{JSON_EXTENSION}"))
}

pub fn result_file(workspace: &Path, request_id: &str) -> PathBuf {
    join_parts(workspace, &COMPILE_RESULTS_DIR).join(format!("{request_id}.{JSON_EXTENSION}"))
}

pub fn heartbeat_file(workspace: &Path) -> PathBuf {
    join_parts(workspace, &HEARTBEAT_FILE)
}

fn write_request(workspace: &Path, request_id: &str) -> std::io::Result<()> {
    write_atomic(&request_file(workspace, request_id), EMPTY_REQUEST_BODY)
}

#[cfg(test)]
#[path = "../tests/unit/refresh_tests.rs"]
mod tests;

//! Unity console log extraction from compile results, editor heartbeat and Editor.log.

use crate::models::constants::console::*;
use crate::status::{last_compile, last_heartbeat};
use aidp_api_types::{UnityConsoleEntry, UnityConsoleLevel, UnityConsoleResponse};
use aidp_util::paths::to_forward_slashes;
use serde_json::Value;
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Resolves the OS-default Unity `Editor.log` path, or `AIDP_UNITY_EDITOR_LOG` when set.
pub fn default_editor_log_path() -> Option<PathBuf> {
    if let Some(override_path) = std::env::var_os(UNITY_LOG_ENV).filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(override_path));
    }
    #[cfg(windows)]
    {
        let local = std::env::var_os(LOCAL_APP_DATA_ENV)?;
        Some(
            PathBuf::from(local)
                .join("Unity")
                .join("Editor")
                .join(EDITOR_LOG_FILE),
        )
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os(HOME_ENV)?;
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("Logs")
                .join("Unity")
                .join(EDITOR_LOG_FILE),
        )
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let home = std::env::var_os(HOME_ENV)?;
        Some(
            PathBuf::from(home)
                .join(".config")
                .join("unity3d")
                .join(EDITOR_LOG_FILE),
        )
    }
}

fn read_tail(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let start = len.saturating_sub(max_bytes);
    if start > 0 {
        file.seek(SeekFrom::Start(start)).ok()?;
    }
    let mut buf = Vec::new();
    file.take(max_bytes).read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf).into_owned();
    if start > 0 {
        if let Some((_, rest)) = text.split_once('\n') {
            return Some(rest.to_string());
        }
    }
    Some(text)
}

fn parse_compiler_line(
    line: &str,
) -> Option<(UnityConsoleLevel, Option<String>, Option<u32>, String)> {
    let trimmed = line.trim();
    for (marker, level) in [
        (COMPILE_ERROR_MARKER, UnityConsoleLevel::Error),
        (COMPILE_WARNING_MARKER, UnityConsoleLevel::Warning),
    ] {
        if let Some((loc, rest)) = trimmed.split_once(marker) {
            let code_msg = format!("{COMPILE_CODE_PREFIX}{rest}");
            let (file, line_no) = if let Some((f, coords)) = loc.rsplit_once('(') {
                let num = coords
                    .trim_end_matches(')')
                    .split(',')
                    .next()
                    .and_then(|s| s.parse::<u32>().ok());
                (Some(to_forward_slashes(f.trim())), num)
            } else {
                (None, None)
            };
            return Some((level, file, line_no, code_msg));
        }
    }
    None
}

fn is_stack_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    STACK_PREFIXES
        .iter()
        .any(|prefix| trimmed.starts_with(prefix))
        || trimmed.contains(STACK_ASSETS_MARKER)
}

fn dedupe_key(
    level: UnityConsoleLevel,
    file: Option<&str>,
    line: Option<u32>,
    message: &str,
) -> String {
    format!(
        "{level:?}:{}:{}:{message}",
        file.unwrap_or_default(),
        line.unwrap_or(0)
    )
}

fn classify_log_line(line: &str) -> Option<UnityConsoleLevel> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains(EXCEPTION_MARKER)
        || trimmed.contains(LOG_ERROR_MARKER)
        || trimmed.starts_with(ERROR_PREFIX)
        || trimmed.starts_with(ASSERTION_PREFIX)
    {
        return Some(UnityConsoleLevel::Error);
    }
    if trimmed.contains(LOG_WARNING_MARKER) || trimmed.starts_with(WARNING_PREFIX) {
        return Some(UnityConsoleLevel::Warning);
    }
    if LOG_PLAIN_MARKERS
        .iter()
        .any(|marker| trimmed.contains(marker))
    {
        return Some(UnityConsoleLevel::Log);
    }
    None
}

/// Parses Unity `Editor.log` lines into structured console entries with grouped stack traces.
pub fn parse_editor_log(text: &str) -> Vec<UnityConsoleEntry> {
    let lines: Vec<&str> = text.lines().collect();
    let mut entries = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let raw = lines[index];
        let trimmed = raw.trim();
        if let Some((level, file, line, message)) = parse_compiler_line(trimmed) {
            entries.push(UnityConsoleEntry {
                id: format!("log-{index}"),
                level,
                message,
                stack: None,
                file,
                line,
                source: SOURCE_EDITOR_LOG.to_string(),
            });
            index += 1;
            continue;
        }
        if let Some(level) = classify_log_line(trimmed) {
            let mut stack_lines = Vec::new();
            let mut next = index + 1;
            while next < lines.len() && stack_lines.len() < MAX_STACK_LINES {
                let candidate = lines[next].trim_end();
                if candidate.trim().is_empty() || !is_stack_line(candidate) {
                    break;
                }
                stack_lines.push(candidate.trim().to_string());
                next += 1;
            }
            entries.push(UnityConsoleEntry {
                id: format!("log-{index}"),
                level,
                message: trimmed.to_string(),
                stack: (!stack_lines.is_empty()).then(|| stack_lines.join("\n")),
                file: None,
                line: None,
                source: SOURCE_EDITOR_LOG.to_string(),
            });
            index = next;
            continue;
        }
        index += 1;
    }
    entries
}

/// Collects Unity console entries from compile results, heartbeat and `Editor.log`, filtered and bounded.
pub fn collect_console(
    project_id: &str,
    project_path: &Path,
    editor_log: Option<&Path>,
    level_filter: Option<&str>,
    limit: usize,
) -> UnityConsoleResponse {
    let bounded = limit.clamp(1, MAX_CONSOLE_LIMIT);
    let mut all = Vec::new();
    let mut seen = HashSet::new();

    if let Value::Object(compile) = last_compile(project_path) {
        if let Some(errors) = compile.get(KEY_COMPILE_ERRORS).and_then(Value::as_array) {
            for (idx, err) in errors.iter().enumerate() {
                let message = err
                    .get(KEY_COMPILE_MESSAGE)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                if message.is_empty() {
                    continue;
                }
                let file = err
                    .get(KEY_COMPILE_FILE)
                    .and_then(Value::as_str)
                    .map(to_forward_slashes);
                let line = err
                    .get(KEY_COMPILE_LINE)
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok());
                let key = dedupe_key(UnityConsoleLevel::Error, file.as_deref(), line, &message);
                if seen.insert(key) {
                    all.push(UnityConsoleEntry {
                        id: format!("compile-{idx}"),
                        level: UnityConsoleLevel::Error,
                        message,
                        stack: None,
                        file,
                        line,
                        source: SOURCE_COMPILE.to_string(),
                    });
                }
            }
        }
    }

    if let Value::Object(hb) = last_heartbeat(project_path) {
        if let Some(last_err) = hb
            .get(KEY_HEARTBEAT_LAST_ERROR)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let key = dedupe_key(UnityConsoleLevel::Error, None, None, last_err);
            if seen.insert(key) {
                all.push(UnityConsoleEntry {
                    id: HEARTBEAT_ENTRY_ID.to_string(),
                    level: UnityConsoleLevel::Error,
                    message: last_err.to_string(),
                    stack: None,
                    file: None,
                    line: None,
                    source: SOURCE_HEARTBEAT.to_string(),
                });
            }
        }
    }

    let editor_log_path = editor_log
        .filter(|path| path.is_file())
        .map(|path| to_forward_slashes(&path.to_string_lossy()));
    if let Some(path) = editor_log.filter(|path| path.is_file()) {
        if let Some(text) = read_tail(path, EDITOR_LOG_TAIL_BYTES) {
            let mut parsed = parse_editor_log(&text);
            parsed.reverse();
            for entry in parsed {
                let key = dedupe_key(
                    entry.level,
                    entry.file.as_deref(),
                    entry.line,
                    &entry.message,
                );
                if seen.insert(key) {
                    all.push(entry);
                }
            }
        }
    }

    let wanted = match level_filter.map(str::to_lowercase).as_deref() {
        Some(LEVEL_ERROR) => Some(UnityConsoleLevel::Error),
        Some(LEVEL_WARNING) => Some(UnityConsoleLevel::Warning),
        Some(LEVEL_LOG) => Some(UnityConsoleLevel::Log),
        _ => None,
    };
    let entries: Vec<UnityConsoleEntry> = all
        .into_iter()
        .filter(|entry| wanted.is_none_or(|lvl| entry.level == lvl))
        .take(bounded)
        .collect();

    UnityConsoleResponse {
        project: project_id.to_string(),
        editor_log_path,
        entries,
    }
}

#[cfg(test)]
#[path = "../tests/unit/console_tests.rs"]
mod tests;

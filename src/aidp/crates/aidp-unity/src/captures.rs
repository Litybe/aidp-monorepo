//! Playtest captures of a project: the PNG and GIF files of the latest result.

use crate::models::constants::captures::*;
use crate::status::{latest_playtest, playtest_results_dir};
use aidp_api_types::models::capture_file::CaptureFile;
use aidp_api_types::models::capture_list::CaptureList;
use serde_json::Value;
use std::path::Path;

#[cfg(test)]
#[path = "../tests/unit/captures_tests.rs"]
mod tests;

fn safe_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with(HIDDEN_PREFIX)
        && !id.contains([PATH_SEPARATOR, ESCAPED_SEPARATOR])
}

fn capture_kind(name: &str) -> Option<&'static str> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        KIND_PNG => Some(KIND_PNG),
        KIND_GIF => Some(KIND_GIF),
        _ => None,
    }
}

fn walk(dir: &Path, relative: &str, depth: usize, out: &mut Vec<(String, u64, &'static str)>) {
    if depth > MAX_CAPTURE_DEPTH || out.len() >= MAX_CAPTURE_ENTRIES {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.filter_map(Result::ok) {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}{PATH_SEPARATOR}{name}")
        };
        if file_type.is_dir() {
            walk(&entry.path(), &path, depth + 1, out);
        } else if file_type.is_file() {
            if let Some(kind) = capture_kind(&name) {
                out.push((path, entry.metadata().map_or(0, |meta| meta.len()), kind));
            }
        }
    }
}

fn stage_of(path: &str) -> &str {
    path.split_once(PATH_SEPARATOR)
        .map_or("", |(first, _)| first)
}

/// `{ id, passed, files: [{ path, size, kind }] }` of the latest playtest; `path` is relative to the results folder.
pub fn latest_captures(project: &Path) -> Value {
    serde_json::to_value(listing(project)).unwrap_or_default()
}

fn listing(project: &Path) -> CaptureList {
    let Some(last) = latest_playtest(project) else {
        return CaptureList::default();
    };
    let Some(id) = last.id.as_str().filter(|id| safe_id(id)) else {
        return CaptureList::default();
    };
    let mut found = Vec::new();
    walk(&playtest_results_dir(project).join(id), "", 0, &mut found);
    found.sort_by(|a, b| (stage_of(&a.0), &a.0).cmp(&(stage_of(&b.0), &b.0)));
    CaptureList {
        id: Some(id.to_string()),
        files: found
            .into_iter()
            .map(|(path, size, kind)| CaptureFile {
                path: format!("{id}{PATH_SEPARATOR}{path}"),
                size,
                kind: kind.to_string(),
            })
            .collect(),
        passed: last.passed,
    }
}

//! Bounded listing of relative file paths in a session workspace.

use crate::models::constants::session_files::*;
use aidp_api_types::SessionFileList;
use aidp_util::paths::to_forward_slashes;
use std::path::{Path, PathBuf};

/// Lists relative file paths under `root`, bounded by depth, visited entries and `limit`.
pub fn list_workspace_files(root: &Path, query: Option<&str>, limit: usize) -> SessionFileList {
    let bounded = limit.clamp(1, MAX_FILE_LIMIT);
    if !root.is_dir() {
        return SessionFileList::default();
    }
    let mut all = Vec::new();
    let mut visited = 0usize;
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    let mut truncated = false;

    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<_> = entries.flatten().collect();
        children.sort_by_key(|e| e.file_name());
        for entry in children {
            if visited >= MAX_WALK_VISITED {
                truncated = true;
                break;
            }
            visited += 1;
            let path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if ft.is_dir() {
                if SKIPPED_DIRS.contains(&name_str.as_ref()) {
                    continue;
                }
                if depth + 1 < MAX_WALK_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if ft.is_file() {
                if let Ok(rel) = path.strip_prefix(root) {
                    all.push(to_forward_slashes(&rel.to_string_lossy()));
                }
            }
        }
        if truncated {
            break;
        }
    }

    let filter = query
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let mut prefix_hits = Vec::new();
    let mut name_hits = Vec::new();
    let mut body_hits = Vec::new();
    for file in all {
        if let Some(ref f) = filter {
            let lower = file.to_lowercase();
            let base = lower.rsplit('/').next().unwrap_or(&lower);
            if base.starts_with(f) {
                prefix_hits.push(file);
            } else if base.contains(f) {
                name_hits.push(file);
            } else if lower.contains(f) {
                body_hits.push(file);
            }
        } else {
            body_hits.push(file);
        }
    }
    prefix_hits.sort();
    name_hits.sort();
    body_hits.sort();
    let total = prefix_hits.len() + name_hits.len() + body_hits.len();
    if total > bounded {
        truncated = true;
    }
    let files = prefix_hits
        .into_iter()
        .chain(name_hits)
        .chain(body_hits)
        .take(bounded)
        .collect();
    SessionFileList { files, truncated }
}

#[cfg(test)]
#[path = "../tests/unit/session_files_tests.rs"]
mod tests;

//! Recognises a Unity project folder.

use crate::models::constants::project::UNITY_PROJECT_MARKER;
use std::path::Path;

const VERSION_KEY: &str = "m_EditorVersion:";

/// True when `workspace` is a Unity project (it has `ProjectSettings/ProjectVersion.txt`).
pub fn is_unity_project(workspace: &Path) -> bool {
    workspace.join(UNITY_PROJECT_MARKER).is_file()
}

/// The `m_EditorVersion` of the Unity project at `root`, `None` when the file does not name one.
pub fn editor_version(root: &Path) -> Option<String> {
    let text = aidp_util::text::read_text_file(root.join(UNITY_PROJECT_MARKER)).ok()?;
    text.lines().find_map(|line| {
        let version = line.strip_prefix(VERSION_KEY)?.split_whitespace().next()?;
        Some(version.to_string())
    })
}

#[cfg(test)]
#[path = "../tests/unit/project_tests.rs"]
mod tests;

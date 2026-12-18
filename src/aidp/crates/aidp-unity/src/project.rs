//! Recognises a Unity project folder.

use crate::models::constants::project::UNITY_PROJECT_MARKER;
use std::path::Path;

/// True when `workspace` is a Unity project (it has `ProjectSettings/ProjectVersion.txt`).
pub fn is_unity_project(workspace: &Path) -> bool {
    workspace.join(UNITY_PROJECT_MARKER).is_file()
}

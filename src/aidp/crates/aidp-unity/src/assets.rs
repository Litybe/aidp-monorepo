//! Confinement of the paths a caller names inside a Unity project.

use std::path::{Component, Path, PathBuf};

pub const ASSETS_DIR: &str = "Assets";

/// `relative` under `root`, `None` when a part of it is missing or is a symbolic link.
pub(crate) fn unlinked_path(root: &Path, relative: &Path) -> Option<PathBuf> {
    let mut current = root.to_path_buf();
    for part in relative.components() {
        current.push(part);
        if std::fs::symlink_metadata(&current)
            .ok()?
            .file_type()
            .is_symlink()
        {
            return None;
        }
    }
    Some(current)
}

/// The regular file `rel` (`Assets/...`) names under `project`, `None` when it is not a plain relative
/// path inside `Assets/`, crosses a symbolic link or escapes the folder.
pub fn resolve_asset(project: &Path, rel: &str) -> Option<PathBuf> {
    if rel.contains('\0') || rel.contains('\\') {
        return None;
    }
    let relative = Path::new(rel);
    let mut parts = relative.components();
    if !matches!(parts.next(), Some(Component::Normal(first)) if first == ASSETS_DIR)
        || !parts.all(|c| matches!(c, Component::Normal(_)))
        || relative.components().count() < 2
    {
        return None;
    }
    let current = unlinked_path(project, relative)?;
    let assets = project.join(ASSETS_DIR).canonicalize().ok()?;
    let resolved = current.canonicalize().ok()?;
    (resolved.starts_with(assets) && resolved.is_file()).then_some(resolved)
}

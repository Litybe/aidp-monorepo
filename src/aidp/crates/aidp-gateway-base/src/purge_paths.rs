//! Guarded deletion of what a purge removes from disk: a path read back from the database is never trusted.

use std::path::{Component, Path};

/// True when `path` has a parent, no `..` and ends with the component `name`; `absolute` also demands an absolute path.
fn is_target(path: &Path, name: &str, absolute: bool) -> bool {
    path.file_name().is_some_and(|last| last == name)
        && path
            .parent()
            .is_some_and(|parent| !parent.as_os_str().is_empty())
        && !path.components().any(|part| part == Component::ParentDir)
        && (!absolute || path.is_absolute())
}

/// Removes the directory `path` when it passes [`is_target`]; logs and skips otherwise. Returns true when it was removed.
pub fn remove_dir(path: &Path, name: &str, absolute: bool) -> bool {
    if !is_target(path, name, absolute) {
        tracing::warn!(path = %path.display(), "purge refused to delete a directory outside its expected shape");
        return false;
    }
    match std::fs::remove_dir_all(path) {
        Ok(()) => true,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, path = %path.display(), "purged directory not removed");
            }
            false
        }
    }
}

/// Removes the file `path` when its name is `<id>` followed by `suffix` with a plain, non-empty `id`; logs and skips otherwise.
pub fn remove_file(path: &Path, id: &str, suffix: &str) -> bool {
    let plain = !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != "..";
    let named = path
        .file_name()
        .is_some_and(|last| last == format!("{id}{suffix}").as_str());
    if !plain || !named {
        tracing::warn!(path = %path.display(), "purge refused to delete a file outside its expected shape");
        return false;
    }
    std::fs::remove_file(path).is_ok()
}

#[cfg(test)]
#[path = "../tests/unit/purge_paths_tests.rs"]
mod tests;

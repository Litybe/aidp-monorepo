//! A file named under a root, refused once it resolves outside of it.

use std::path::{Path, PathBuf};

/// The canonical path of the regular file `candidate` inside `root`; without `follow_links`, a
/// symbolic link met below `root` refuses it.
pub fn confined_file(root: &Path, candidate: &Path, follow_links: bool) -> Option<PathBuf> {
    let canonical_root = root.canonicalize().ok()?;
    if !follow_links {
        let mut current = canonical_root.clone();
        for part in candidate.strip_prefix(root).ok()?.components() {
            current.push(part);
            if is_link(&current) {
                return None;
            }
        }
    }
    let resolved = candidate.canonicalize().ok()?;
    (resolved.starts_with(&canonical_root) && resolved.is_file()).then_some(resolved)
}

/// True when `path` is a symbolic link or cannot be read.
fn is_link(path: &Path) -> bool {
    std::fs::symlink_metadata(path).map_or(true, |meta| meta.file_type().is_symlink())
}

#[cfg(test)]
#[path = "../tests/unit/confined_file_tests.rs"]
mod tests;

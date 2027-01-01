//! Writes a fixture file, parents included.

use std::path::{Path, PathBuf};

/// Writes `content` to `root/relative` and returns that path; an absolute `relative` replaces `root`.
pub fn write_file(root: &Path, relative: impl AsRef<Path>, content: impl AsRef<[u8]>) -> PathBuf {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

#[cfg(test)]
#[path = "../tests/unit/write_file_tests.rs"]
mod tests;

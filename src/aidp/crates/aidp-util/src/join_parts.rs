//! A path built from its parts, one folder at a time.

use std::path::{Path, PathBuf};

/// `root` followed by every entry of `parts`, with the separator of the platform.
pub fn join_parts(root: &Path, parts: &[&str]) -> PathBuf {
    parts
        .iter()
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

#[cfg(test)]
#[path = "../tests/unit/join_parts_tests.rs"]
mod tests;

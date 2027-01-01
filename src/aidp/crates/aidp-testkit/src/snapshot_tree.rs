use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use aidp_util::paths::to_forward_slashes;

/// Walk a directory recursively, collecting every file's path relative to the base directory
/// alongside its bytes, so two snapshots can be compared byte for byte to prove a dry run
/// wrote nothing.
///
/// # Returns
/// A BTreeMap where keys are file paths relative to the base directory using `/` separators
/// (never `\` even on Windows), and values are the file contents as bytes.
pub fn snapshot_tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else if let Ok(bytes) = fs::read(&path) {
                let relative = path.strip_prefix(base).unwrap().to_string_lossy();
                let rel = to_forward_slashes(&relative);
                out.insert(rel, bytes);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Size and modification time of every file and directory below `dir`, keyed by relative path
/// with `/` separators, so two readings prove nothing was created, removed or rewritten.
pub fn tree_stamps(dir: &Path) -> BTreeMap<String, (u64, Option<std::time::SystemTime>)> {
    fn walk(
        base: &Path,
        dir: &Path,
        out: &mut BTreeMap<String, (u64, Option<std::time::SystemTime>)>,
    ) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = fs::metadata(&path) {
                let relative = path.strip_prefix(base).unwrap().to_string_lossy();
                let rel = to_forward_slashes(&relative);
                out.insert(rel, (meta.len(), meta.modified().ok()));
            }
            if path.is_dir() {
                walk(base, &path, out);
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[cfg(test)]
#[path = "../tests/unit/snapshot_tree_tests.rs"]
mod tests;

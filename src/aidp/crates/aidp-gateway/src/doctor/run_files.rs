//! The files of the stage directories of a run.

use std::fs::DirEntry;
use std::path::{Path, PathBuf};

/// The stage directories of `run_dir`, in the order the file system lists them.
pub fn stage_dirs(run_dir: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(run_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
}

/// The entries of every stage directory of `run_dir` that `keep` accepts.
pub fn stage_files(
    run_dir: &Path,
    keep: impl Fn(&DirEntry) -> bool,
) -> impl Iterator<Item = PathBuf> {
    stage_dirs(run_dir)
        .flat_map(|stage| std::fs::read_dir(stage).into_iter().flatten().flatten())
        .filter(keep)
        .map(|entry| entry.path())
}

/// True for a regular file of at most `max_bytes`.
pub fn is_small_file(entry: &DirEntry, max_bytes: u64) -> bool {
    entry
        .metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() <= max_bytes)
}

#[cfg(test)]
#[path = "../../tests/unit/doctor_run_files_tests.rs"]
mod tests;

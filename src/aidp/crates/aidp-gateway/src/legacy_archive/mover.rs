//! Moves a file or folder: a rename, else copy, verify and remove (another volume).

use anyhow::{bail, Context};
use std::fs;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

const COMPARE_CHUNK_BYTES: usize = 64 * 1024;

/// Which files of one entry reached the archive, which are still in place, and why it stopped.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MoveOutcome {
    pub moved: Vec<PathBuf>,
    pub remaining: Vec<PathBuf>,
    pub error: Option<String>,
}

/// The two filesystem calls a move may fail on; replaceable to prove the failure paths.
pub struct FileOps<'a> {
    pub rename: &'a dyn Fn(&Path, &Path) -> std::io::Result<()>,
    pub remove_file: &'a dyn Fn(&Path) -> std::io::Result<()>,
}

/// The real filesystem.
pub const REAL_OPS: FileOps<'static> = FileOps {
    rename: &|from, to| fs::rename(from, to),
    remove_file: &|path| fs::remove_file(path),
};

/// Moves `source` to `destination`, creating its parents; never overwrites a different file.
#[cfg(test)]
pub fn move_path(source: &Path, destination: &Path) -> anyhow::Result<()> {
    let outcome = move_tree(source, destination, &REAL_OPS);
    match outcome.error {
        None => Ok(()),
        Some(error) => bail!("{error}"),
    }
}

/// Moves a file, or a folder file by file; a verified copy is never discarded and a source folder
/// is never removed recursively. Stops at the first error, keeping everything already moved.
pub fn move_tree(source: &Path, destination: &Path, ops: &FileOps) -> MoveOutcome {
    let mut outcome = MoveOutcome::default();
    if source.is_dir() && destination.exists() && !destination.is_dir() {
        outcome.error = Some(format!("{} already exists", destination.display()));
        outcome.remaining = tree_files(source);
        return outcome;
    }
    if !source.is_dir() && destination.exists() {
        match same_content(source, destination) {
            Ok(true) => {}
            _ => {
                outcome.error = Some(format!("{} already exists", destination.display()));
                outcome.remaining = vec![source.to_path_buf()];
                return outcome;
            }
        }
    }
    if let Some(parent) = destination.parent() {
        if let Err(error) = fs::create_dir_all(parent) {
            outcome.error = Some(format!("creating {}: {error}", parent.display()));
            outcome.remaining = tree_files(source);
            return outcome;
        }
    }
    if !destination.exists() && (ops.rename)(source, destination).is_ok() {
        outcome.moved = vec![source.to_path_buf()];
        return outcome;
    }
    let files = tree_files(source);
    for (position, file) in files.iter().enumerate() {
        let target = if source.is_dir() && file != source {
            destination.join(file.strip_prefix(source).unwrap_or(file))
        } else {
            destination.to_path_buf()
        };
        match move_file(file, &target, ops) {
            Ok(()) => outcome.moved.push(file.clone()),
            Err(error) => {
                outcome.error = Some(format!("{}: {error:#}", file.display()));
                outcome.remaining = files[position..].to_vec();
                return outcome;
            }
        }
    }
    if source.is_dir() {
        if let Err(error) = remove_empty_dirs(source) {
            outcome.error = Some(format!(
                "every file moved but {} could not be removed: {error}",
                source.display()
            ));
        }
    }
    outcome
}

fn move_file(source: &Path, destination: &Path, ops: &FileOps) -> anyhow::Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    if is_link(source) {
        return move_link(source, destination, ops);
    }
    if destination.exists() {
        if !same_content(source, destination)? {
            bail!(
                "{} already exists with other content",
                destination.display()
            );
        }
    } else if (ops.rename)(source, destination).is_ok() {
        return Ok(());
    } else if let Err(error) = fs::copy(source, destination)
        .map(|_| ())
        .map_err(anyhow::Error::from)
        .and_then(|()| match same_content(source, destination)? {
            true => Ok(()),
            false => bail!("{} differs from its copy", source.display()),
        })
    {
        let _ = fs::remove_file(destination);
        return Err(error.context("copying"));
    }
    release_read_only(source);
    (ops.remove_file)(source).with_context(|| {
        format!(
            "removing the source after a verified copy (the copy in {} is kept)",
            destination.display()
        )
    })
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink())
}

/// Moves a symbolic link (or junction) by recreating it at the destination and removing the link
/// itself, never what it points to: a link to a folder cannot be copied as a file.
fn move_link(source: &Path, destination: &Path, ops: &FileOps) -> anyhow::Result<()> {
    let target =
        fs::read_link(source).with_context(|| format!("reading the link {}", source.display()))?;
    if fs::symlink_metadata(destination).is_ok() {
        match fs::read_link(destination) {
            Ok(existing) if existing == target => {}
            _ => bail!("{} already exists", destination.display()),
        }
    } else {
        create_link(&target, source, destination)
            .with_context(|| format!("recreating the link at {}", destination.display()))?;
    }
    remove_link(source, ops)
}

#[cfg(unix)]
fn create_link(target: &Path, _source: &Path, destination: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, destination)
}

#[cfg(windows)]
fn create_link(target: &Path, source: &Path, destination: &Path) -> std::io::Result<()> {
    if fs::metadata(source).is_ok_and(|metadata| metadata.is_dir()) {
        std::os::windows::fs::symlink_dir(target, destination)
    } else {
        std::os::windows::fs::symlink_file(target, destination)
    }
}

#[cfg(not(any(unix, windows)))]
fn create_link(_target: &Path, _source: &Path, _destination: &Path) -> std::io::Result<()> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

/// Removes the link `path` itself; a folder link on Windows goes through `remove_dir`.
fn remove_link(path: &Path, ops: &FileOps) -> anyhow::Result<()> {
    if cfg!(windows) && fs::metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
        return fs::remove_dir(path)
            .with_context(|| format!("removing the link {}", path.display()));
    }
    (ops.remove_file)(path).with_context(|| format!("removing the link {}", path.display()))
}

/// Clears the read-only attribute of a source file whose verified copy exists, so it can be removed.
#[allow(
    clippy::permissions_set_readonly_false,
    reason = "the file is removed right after, its wider mode never outlives it"
)]
fn release_read_only(path: &Path) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    let mut permissions = metadata.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        let _ = fs::set_permissions(path, permissions);
    }
}

fn tree_files(path: &Path) -> Vec<PathBuf> {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return Vec::new();
    };
    if !metadata.is_dir() {
        return vec![path.to_path_buf()];
    }
    let mut children: Vec<PathBuf> = fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    children.sort();
    children
        .iter()
        .flat_map(|child| tree_files(child))
        .collect()
}

fn remove_empty_dirs(dir: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if fs::symlink_metadata(&path)?.file_type().is_dir() {
            remove_empty_dirs(&path)?;
        }
    }
    fs::remove_dir(dir)
}

fn same_content(left: &Path, right: &Path) -> std::io::Result<bool> {
    if fs::metadata(left)?.len() != fs::metadata(right)?.len() {
        return Ok(false);
    }
    let mut left = BufReader::new(fs::File::open(left)?);
    let mut right = BufReader::new(fs::File::open(right)?);
    let mut left_chunk = vec![0u8; COMPARE_CHUNK_BYTES];
    let mut right_chunk = vec![0u8; COMPARE_CHUNK_BYTES];
    loop {
        let read = left.read(&mut left_chunk)?;
        if read == 0 {
            return Ok(true);
        }
        right.read_exact(&mut right_chunk[..read])?;
        if left_chunk[..read] != right_chunk[..read] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/legacy_archive_mover_tests.rs"]
mod tests;

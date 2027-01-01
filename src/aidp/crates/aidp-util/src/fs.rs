//! Reading a file under a size limit, and writing one so that a reader sees the old content or the
//! new one, never a part of it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Symbolic links followed before a chain is taken for a loop.
const MAX_LINKS: usize = 40;
#[cfg(unix)]
const OWNER_ONLY_MODE: u32 = 0o600;

/// Why [`read_capped`] returned no content.
#[derive(Debug)]
pub enum ReadCappedError {
    TooLarge,
    Io(io::Error),
}

impl std::fmt::Display for ReadCappedError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => formatter.write_str("the file exceeds its size limit"),
            Self::Io(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ReadCappedError {}

impl From<io::Error> for ReadCappedError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The content of `path`, refused when it is longer than `max` bytes.
pub fn read_capped(path: &Path, max: u64) -> Result<Vec<u8>, ReadCappedError> {
    let bytes = read_prefix(path, max.saturating_add(1))?;
    if bytes.len() as u64 > max {
        return Err(ReadCappedError::TooLarge);
    }
    Ok(bytes)
}

/// [`read_capped`] for UTF-8 text; anything else is an `InvalidData` error.
pub fn read_text_capped(path: &Path, max: u64) -> Result<String, ReadCappedError> {
    let bytes = read_capped(path, max)?;
    let mut text = String::new();
    bytes.as_slice().read_to_string(&mut text)?;
    Ok(text)
}

/// The first `max` bytes of `path`, all of it when it is shorter.
pub fn read_prefix(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(max).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Replaces the content of `path` through a temporary sibling renamed over it. A symbolic link is
/// followed, permissions are kept, no parent is created; a device or pipe is written in place.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|target| !target.is_file() && !target.is_dir()) {
        return fs::write(path, bytes);
    }
    replace(path, bytes, OpenOptions::new().write(true).create_new(true))
}

/// [`write_atomic`] for a file holding secrets: when `path` does not exist yet, it is created
/// readable by its owner only on Unix.
pub fn write_atomic_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, OWNER_ONLY_MODE);
    replace(path, bytes, &options)
}

fn replace(path: &Path, bytes: &[u8], options: &OpenOptions) -> io::Result<()> {
    let target = link_target(path)?;
    let temporary = temporary_sibling(&target)?;
    let file = options.open(&temporary)?;
    let created = file.metadata()?.permissions();
    let written = fill(file, &target, bytes).and_then(|()| fs::rename(&temporary, &target));
    if written.is_err() {
        let _ = fs::set_permissions(&temporary, created);
        let _ = fs::remove_file(&temporary);
    }
    written
}

fn fill(mut file: File, target: &Path, bytes: &[u8]) -> io::Result<()> {
    match fs::metadata(target) {
        Ok(existing) => file.set_permissions(existing.permissions())?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    file.write_all(bytes)?;
    file.sync_all()
}

fn link_target(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    for _ in 0..MAX_LINKS {
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let next = fs::read_link(&current)?;
                current = match current.parent() {
                    Some(parent) => parent.join(next),
                    None => next,
                };
            }
            Ok(_) => return Ok(current),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(current),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(format!(
        "too many symbolic links: {}",
        path.display()
    )))
}

fn temporary_sibling(target: &Path) -> io::Result<PathBuf> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let Some(name) = target.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("not a file path: {}", target.display()),
        ));
    };
    let mut temporary = std::ffi::OsString::from(".");
    temporary.push(name);
    temporary.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    Ok(target.with_file_name(temporary))
}

#[cfg(test)]
#[path = "../tests/unit/fs_tests.rs"]
mod tests;

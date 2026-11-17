//! Moves a file or folder: a rename, else copy, verify and remove (another volume).

use anyhow::{bail, Context};
use std::fs;
use std::io::{BufReader, Read};
use std::path::Path;

const COMPARE_CHUNK_BYTES: usize = 64 * 1024;

/// Moves `source` to `destination`, creating its parents; never overwrites.
/// On a failed copy or verification the partial copy is removed and `source` is left untouched.
pub fn move_path(source: &Path, destination: &Path) -> anyhow::Result<()> {
    if destination.exists() {
        bail!("{} already exists", destination.display());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    if fs::rename(source, destination).is_ok() {
        return Ok(());
    }
    copy_verify_remove(source, destination)
}

fn copy_verify_remove(source: &Path, destination: &Path) -> anyhow::Result<()> {
    let outcome = copy_tree(source, destination).and_then(|()| verify_tree(source, destination));
    if let Err(error) = outcome {
        discard(destination);
        return Err(error.context(format!("copying {}", source.display())));
    }
    let removed = if source.is_dir() {
        fs::remove_dir_all(source)
    } else {
        fs::remove_file(source)
    };
    if let Err(error) = removed {
        discard(destination);
        return Err(anyhow::Error::new(error).context(format!(
            "removing {} after the copy (the copy was dropped)",
            source.display()
        )));
    }
    Ok(())
}

fn discard(path: &Path) {
    let _ = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
}

fn copy_tree(source: &Path, destination: &Path) -> anyhow::Result<()> {
    if source.is_dir() {
        fs::create_dir_all(destination)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, destination)?;
    }
    Ok(())
}

fn verify_tree(source: &Path, destination: &Path) -> anyhow::Result<()> {
    if source.is_dir() {
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            verify_tree(&entry.path(), &destination.join(entry.file_name()))?;
        }
        if !destination.is_dir() {
            bail!("{} was not copied", destination.display());
        }
        return Ok(());
    }
    if !same_content(source, destination)? {
        bail!("{} differs from its copy", source.display());
    }
    Ok(())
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

/// Copy, verify and remove without trying a rename first; the fallback path under test.
#[cfg(test)]
pub fn copy_then_remove(source: &Path, destination: &Path) -> anyhow::Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    copy_verify_remove(source, destination)
}

#[cfg(test)]
#[path = "../../tests/unit/legacy_archive_mover_tests.rs"]
mod tests;

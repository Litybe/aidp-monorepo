//! A settings file of the user that aidp edits, such as the hooks settings: read without a
//! byte order mark, its original saved once to `<file>.bak`, then replaced atomically.

use std::io;
use std::path::{Path, PathBuf};

const BACKUP_SUFFIX: &str = ".bak";
const BYTE_ORDER_MARK: char = '\u{feff}';

/// The text of the file, without its byte order mark.
pub fn read_text(path: &Path) -> io::Result<String> {
    let mut text = std::fs::read_to_string(path)?;
    if text.starts_with(BYTE_ORDER_MARK) {
        text.remove(0);
    }
    Ok(text)
}

/// Replaces the file with `text`. Nothing is written when its backup cannot be made.
pub fn replace(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    back_up(path)?;
    aidp_util::fs::write_atomic(path, text.as_bytes())
}

/// Copies the file to `<file>.bak` unless a backup already holds its original.
fn back_up(path: &Path) -> io::Result<()> {
    let backup = PathBuf::from(format!("{}{BACKUP_SUFFIX}", path.display()));
    if !path.is_file() || backup.is_file() {
        return Ok(());
    }
    std::fs::copy(path, &backup).map(drop).map_err(|error| {
        let _ = std::fs::remove_file(&backup);
        io::Error::new(
            error.kind(),
            format!("backup {}: {error}", backup.display()),
        )
    })
}

#[cfg(test)]
#[path = "../tests/unit/user_settings_tests.rs"]
mod tests;

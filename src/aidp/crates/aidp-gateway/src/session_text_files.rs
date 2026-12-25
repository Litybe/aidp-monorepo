//! Previews of text files in a session workspace, under the same roots as its images.

use crate::models::constants::session_text_files::*;
use crate::session_images::{guard_path, image_mime, Refusal};
use crate::worktrees::BRANCH_WORKTREES_DIR;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// True for a repository internal, a secret or a key file, which no route may serve. The session
/// checkouts under `.aidp/worktrees` are project files, unlike the rest of `.aidp`.
pub fn is_denied_name(name: &str) -> bool {
    let path = Path::new(name);
    let folders: Vec<String> = path
        .components()
        .filter_map(|part| match part {
            Component::Normal(segment) => Some(segment.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    let denied_dir = folders.iter().enumerate().any(|(index, folder)| {
        let checkout = folder == AIDP_DIRECTORY
            && folders
                .get(index + 1)
                .is_some_and(|next| next == BRANCH_WORKTREES_DIR);
        DENIED_DIRECTORIES.contains(&folder.as_str()) && !checkout
    });
    let file = path
        .file_name()
        .map(|file| file.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    denied_dir
        || DENIED_NAME_PREFIXES
            .iter()
            .any(|prefix| file.starts_with(prefix))
        || DENIED_EXTENSIONS.contains(&extension.as_str())
}

fn is_previewable_name(name: &str) -> bool {
    let extension = Path::new(name)
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    !is_denied_name(name) && image_mime(&extension).is_none()
}

/// The canonical file `raw` names for a text preview: confined to `roots` like an image, and
/// never a repository internal, a secret (`.env*`, keys) or an image.
pub fn guard_text_path(raw: &str, roots: &[PathBuf]) -> Result<PathBuf, Refusal> {
    guard_path(raw, roots, is_previewable_name, NOT_TEXT_REASON)
}

/// The UTF-8 text of the guarded file `raw`, at most `MAX_TEXT_BYTES` long.
pub fn read_text(raw: &str, roots: &[PathBuf]) -> Result<String, Refusal> {
    let path = guard_text_path(raw, roots)?;
    let file = std::fs::File::open(&path).map_err(|_| Refusal::NotFound)?;
    let mut bytes = Vec::new();
    file.take(MAX_TEXT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Refusal::NotFound)?;
    if bytes.len() as u64 > MAX_TEXT_BYTES {
        return Err(Refusal::TooLarge);
    }
    String::from_utf8(bytes).map_err(|_| Refusal::Unsupported(BINARY_REASON))
}

#[cfg(test)]
#[path = "../tests/unit/session_text_files_tests.rs"]
mod tests;

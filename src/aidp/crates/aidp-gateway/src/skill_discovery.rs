//! The skills on disk: one folder per `SKILL.md`, named by its frontmatter or else by the folder.

use crate::models::constants::slash_commands::{
    FRONTMATTER_DESCRIPTION, FRONTMATTER_NAME, MAX_ENTRIES,
};
use crate::slash_commands::{frontmatter, read_bounded};
use aidp_util::names::SKILL_MANIFEST;
use std::path::{Path, PathBuf};

/// The `SKILL.md` files under `root`, in folders up to `max_depth` below it.
/// A skill folder is not searched further, hidden folders never.
pub(crate) fn manifests(root: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0;
    while let Some((directory, depth)) = pending.pop() {
        let manifest = directory.join(SKILL_MANIFEST);
        if depth > 0 && manifest.is_file() {
            found.push(manifest);
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            if !hidden && depth < max_depth && visited < MAX_ENTRIES && entry.path().is_dir() {
                visited += 1;
                pending.push((entry.path(), depth + 1));
            }
        }
    }
    found.sort();
    found
}

/// The trimmed text of `key` in a frontmatter, unless blank.
pub(crate) fn field(meta: Option<&serde_yaml::Value>, key: &str) -> Option<String> {
    let text = meta?.get(key)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The name and description of the skill of `manifest`; `None` when it cannot be read.
pub(crate) fn describe(manifest: &Path) -> Option<(String, Option<String>)> {
    let content = read_bounded(manifest)?;
    let meta = frontmatter(&content);
    let folder = manifest.parent().and_then(Path::file_name);
    let name = field(meta.as_ref(), FRONTMATTER_NAME)
        .or_else(|| Some(folder?.to_string_lossy().into_owned()))?;
    Some((name, field(meta.as_ref(), FRONTMATTER_DESCRIPTION)))
}

#[cfg(test)]
#[path = "../tests/unit/skill_discovery_tests.rs"]
mod tests;

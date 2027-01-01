//! Where knowledge notes live in the vault, and the checks that keep a path inside `Knowledge/`.

use crate::error::{MemoryError, Result};
use crate::models::constants::knowledge_proposals::{
    NAME_COLLISION_SEPARATOR, NOTES_SUBDIR, WIKILINK_CLOSE, WIKILINK_OPEN,
};
use crate::models::constants::paths::{MARKDOWN_EXT, SEPARATOR};
use crate::models::constants::schema::GLOBAL_PROJECT;
use crate::models::enums::{domain::Domain, proposal_scope::ProposalScope};
use aidp_util::first_free::first_free;
use aidp_util::names::KNOWLEDGE_DIR;
use std::path::{Component, Path, PathBuf};

const ALTERNATE_SEPARATOR: char = '\\';
const INTERNAL_PREFIX: char = '_';

/// `Knowledge/_global/<domain>/<slug>.md` or `Knowledge/<repo>/notes/<domain>/<slug>.md`, vault-relative.
pub fn note_rel_path(scope: ProposalScope, repo: &str, domain: Domain, slug: &str) -> String {
    let owner = match scope {
        ProposalScope::Global => GLOBAL_PROJECT.to_string(),
        ProposalScope::Project => format!("{repo}{SEPARATOR}{NOTES_SUBDIR}"),
    };
    format!("{KNOWLEDGE_DIR}{SEPARATOR}{owner}{SEPARATOR}{domain}{SEPARATOR}{slug}.{MARKDOWN_EXT}")
}

/// A vault-relative path under `Knowledge/`; `..`, absolute paths and other folders are refused.
pub fn knowledge_rel_path(raw: &str) -> Result<String> {
    let unified = raw
        .trim()
        .replace(ALTERNATE_SEPARATOR, &SEPARATOR.to_string());
    let prefix = format!("{KNOWLEDGE_DIR}{SEPARATOR}");
    let relative = unified.strip_prefix(&prefix).unwrap_or(&unified);
    let path = Path::new(relative);
    let escapes = path.is_absolute()
        || relative.as_bytes().get(1) == Some(&b':')
        || relative.is_empty()
        || path
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
        || relative.split(SEPARATOR).any(|part| part == "..");
    if escapes {
        return Err(MemoryError::Invalid(format!(
            "`{raw}` is not a path under {KNOWLEDGE_DIR}/"
        )));
    }
    Ok(format!("{prefix}{relative}"))
}

/// Refuses a note that is not a `.md` of `Knowledge/_global` or `Knowledge/<repo>/notes`; `_`-prefixed folders below are refused.
pub fn ensure_note_target(rel: &str, repo: &str) -> Result<()> {
    let rel = knowledge_rel_path(rel)?;
    let below = rel
        .strip_prefix(&format!("{KNOWLEDGE_DIR}{SEPARATOR}"))
        .unwrap_or(&rel);
    let segments: Vec<&str> = below.split(SEPARATOR).collect();
    let owned = match segments.as_slice() {
        [owner, rest @ ..] if *owner == GLOBAL_PROJECT => !rest.is_empty(),
        [owner, subdir, rest @ ..] if *owner == repo && *subdir == NOTES_SUBDIR => !rest.is_empty(),
        _ => false,
    };
    let internal = segments
        .iter()
        .skip(1)
        .any(|segment| segment.starts_with(INTERNAL_PREFIX));
    let markdown = below.ends_with(&format!(".{MARKDOWN_EXT}"));
    if !owned || internal || !markdown {
        return Err(MemoryError::Invalid(format!(
            "`{rel}` is not a note this repo may change"
        )));
    }
    Ok(())
}

/// The absolute path of a vault-relative path.
pub fn absolute(vault_root: &Path, rel: &str) -> PathBuf {
    rel.split(SEPARATOR)
        .fold(vault_root.to_path_buf(), |path, part| path.join(part))
}

/// `[[Knowledge/.../slug]]` for a vault-relative note path, quoted for a YAML value.
pub fn wikilink(rel: &str) -> String {
    let stem = rel.strip_suffix(&format!(".{MARKDOWN_EXT}")).unwrap_or(rel);
    format!("\"{WIKILINK_OPEN}{stem}{WIKILINK_CLOSE}\"")
}

/// `<dir>/<stem>.md`, or `<stem>-2.md`, `<stem>-3.md`... when the name is taken.
pub fn free_path(dir: &Path, stem: &str) -> PathBuf {
    first_free(|counter| match counter {
        1 => dir.join(format!("{stem}.{MARKDOWN_EXT}")),
        _ => dir.join(format!(
            "{stem}{NAME_COLLISION_SEPARATOR}{counter}.{MARKDOWN_EXT}"
        )),
    })
}

/// A path as stored in a note: relative to the vault, with `/`.
pub fn vault_relative(vault_root: &Path, path: &Path) -> String {
    path.strip_prefix(vault_root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(&SEPARATOR.to_string())
}

#[cfg(test)]
#[path = "../tests/unit/note_paths_tests.rs"]
mod tests;

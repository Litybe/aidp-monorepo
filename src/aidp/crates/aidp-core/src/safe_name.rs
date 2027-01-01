//! Shape validation for the two fields that become (part of) a filesystem
//! path component — a ticket's `key` and `service`. Pure and
//! I/O-free. Moved from `aidp-tickets` (LOC-27) so `aidp-core` can validate
//! the same shapes; `aidp-tickets::safe_name` re-exports it unchanged.
//!
//! This module judges two things, not one. First, *shape* — is `value` safe
//! to use as a single path component without escaping whatever base
//! directory it gets joined onto. Second, whether `value` is safe to land,
//! unescaped, in the two places `index.rs` renders a ticket's `key` and
//! `service` raw: the ticket wikilink built by
//! `index.rs::ticket_link` and the Markdown table row built by
//! `index.rs::dequeue_table` — plus whether it is safe as half of the
//! `<key>.md` filename this becomes on disk, on every platform, since a
//! vault gets synced between machines.
//!
//! It still knows nothing about which names are *reserved* by this crate's
//! own conventions (`unrouted`, `archive`, `.state`) or which services are
//! *known* to the vault — that policy stays in `store.rs::check_service`,
//! which layers its own rules on top of [`check`]. `unrouted` is a real,
//! legitimate service name and must pass this check; so must any Jira key
//! from a project this crate has never heard of. No charset allowlist, no
//! `PREFIX-N` shape requirement — only the specific characters and names
//! that would break something downstream are refused.

use crate::models::enums::safe_name_error::SafeNameError;
use std::path::{Component, Path};

/// Refuse a `key` or `service` value that is not safe to use as a single
/// path component. `kind` is `"key"` or `"service"` and is used only to name
/// the field in the error message.
///
/// Refuses, in order:
/// - an empty or whitespace-only value;
/// - a value starting with `_` or `.` (this also covers the special
///   components `.` and `..`);
/// - a value containing `/`, `\` or `:` (`:` matters even off Windows-style
///   separators: `Path::join("C:x.md")` on Windows carries a drive prefix
///   and *replaces* the base path instead of extending it, so it is a
///   traversal of its own on this repo's primary platform);
/// - a value containing any character below `0x20` (a raw control
///   character, e.g. from a hand-edited frontmatter);
/// - a value containing `[`, `]`, `|`, `#` or a backtick — the characters
///   that would let a hand-edited `key` or `service` break out of the
///   `[[...]]` wikilink `index.rs::ticket_link` builds, or corrupt the
///   Markdown table row `index.rs::dequeue_table` builds, since both render
///   these values unescaped;
/// - a Windows reserved device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`
///   through `COM9`, `LPT1` through `LPT9`), comparing case-insensitively
///   against the stem of `value` — the part before its first `.` — because
///   a `key` becomes `<key>.md` on disk and the reservation applies with an
///   extension too; checked on every platform, not only Windows, so a vault
///   synced between machines accepts or refuses the same names everywhere,
///   and so the rejection is this function's named message instead of an
///   opaque OS error surfacing later out of `fs::create_dir_all`.
///
/// On top of those explicit, readable rules, this also asserts the real
/// invariant: `Path::new(value).components()` must yield exactly one
/// component, a [`Component::Normal`] whose string is exactly `value`. Keep
/// both — the explicit rules give a readable error message, the component
/// assertion is what actually guarantees containment against whatever this
/// list of explicit rules failed to anticipate.
pub fn check(kind: &str, value: &str) -> anyhow::Result<()> {
    if value.trim().is_empty() {
        anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must not be empty or whitespace-only"
        )));
    }
    if value.starts_with('_') || value.starts_with('.') {
        anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must not start with `_` or `.`"
        )));
    }
    if value.contains('/') || value.contains('\\') || value.contains(':') {
        anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must not contain `/`, `\\` or `:`"
        )));
    }
    if value.chars().any(|c| c < '\u{20}') {
        anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must not contain control characters"
        )));
    }
    if value
        .chars()
        .any(|c| matches!(c, '[' | ']' | '|' | '#' | '`'))
    {
        anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must not contain `[`, `]`, `|`, `#` or a backtick"
        )));
    }
    const RESERVED_DEVICE_NAMES: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let stem = value.split('.').next().unwrap_or(value);
    if RESERVED_DEVICE_NAMES
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must not be a Windows reserved device name"
        )));
    }

    let mut components = Path::new(value).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(part)), None) if part.to_str() == Some(value) => Ok(()),
        _ => anyhow::bail!(SafeNameError::Invalid(format!(
            "{kind} `{value}` must be a single plain path component"
        ))),
    }
}

#[cfg(test)]
#[path = "../tests/unit/safe_name_tests.rs"]
mod tests;

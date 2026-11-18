//! One canonical spelling for the paths the state stores and compares. Pure string functions:
//! they behave the same on every OS, so Windows spellings are testable anywhere.

use crate::models::constants::plain_path::{
    DEVICE_QUESTION, MALFORMED_UNC_PREFIX, UNC_MARKER, UNC_PREFIX,
};
use std::path::{Path, PathBuf};

fn is_separator(character: char) -> bool {
    character == '/' || character == '\\'
}

/// True for `C:` followed by anything: a drive path.
pub fn has_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// True for a path starting with two separators.
pub fn is_unc(path: &str) -> bool {
    let mut characters = path.chars();
    matches!((characters.next(), characters.next()), (Some(first), Some(second)) if is_separator(first) && is_separator(second))
}

/// True for a drive or UNC path, whatever the OS running the code.
pub fn is_windows_style(path: &str) -> bool {
    has_drive(path) || is_unc(path)
}

/// The text after a `\\?\` (or `//?/`) prefix, when `path` has one.
fn after_verbatim(path: &str) -> Option<&str> {
    let mut characters = path.char_indices();
    let (_, first) = characters.next()?;
    let (_, second) = characters.next()?;
    let (_, third) = characters.next()?;
    let (end, fourth) = characters.next()?;
    (is_separator(first)
        && is_separator(second)
        && third == DEVICE_QUESTION
        && is_separator(fourth))
    .then(|| &path[end + fourth.len_utf8()..])
}

/// A verbatim path in its plain form: `\\?\C:\x` becomes `C:\x`, `\\?\UNC\server\share\x`
/// becomes `\\server\share\x`; any other text is returned unchanged.
pub fn plain_path_str(text: &str) -> String {
    let Some(rest) = after_verbatim(text) else {
        return text.to_string();
    };
    if has_drive(rest) {
        return rest.to_string();
    }
    let unc_length = UNC_MARKER.len();
    if rest.len() > unc_length
        && rest.is_char_boundary(unc_length)
        && rest[..unc_length].eq_ignore_ascii_case(UNC_MARKER)
        && rest[unc_length..].starts_with(is_separator)
    {
        return format!("{UNC_PREFIX}{}", &rest[unc_length + 1..]);
    }
    text.to_string()
}

/// [`plain_path_str`] on a [`Path`].
pub fn plain_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    match after_verbatim(&text) {
        Some(_) => PathBuf::from(plain_path_str(&text)),
        None => path.to_path_buf(),
    }
}

/// [`plain_path_str`], and a stored `UNC\server\share` written by an earlier build (the verbatim
/// prefix stripped from `\\?\UNC\…`) put back to `\\server\share`.
pub fn repair_stored_path(text: &str) -> String {
    let plain = plain_path_str(text);
    match plain.strip_prefix(MALFORMED_UNC_PREFIX) {
        Some(rest) if !rest.is_empty() && !rest.starts_with(is_separator) => {
            format!("{UNC_PREFIX}{rest}")
        }
        _ => plain,
    }
}

/// `path` without trailing separators; unchanged when nothing else would be left.
pub fn trim_separators(path: &str) -> String {
    let trimmed = path.trim_end_matches(is_separator);
    if trimmed.is_empty() {
        path.to_string()
    } else {
        trimmed.to_string()
    }
}

/// The text after `root` when `path` is `root` itself or lies under it at a component boundary.
/// When either side is a drive or UNC path, case and the separator kind are ignored.
pub fn path_under<'a>(path: &'a str, root: &str) -> Option<&'a str> {
    let windows = is_windows_style(root) || is_windows_style(path);
    let mut candidate = path.char_indices();
    for expected in root.chars() {
        let (_, found) = candidate.next()?;
        let same = if windows {
            (is_separator(expected) && is_separator(found))
                || expected.to_lowercase().eq(found.to_lowercase())
        } else {
            expected == found
        };
        if !same {
            return None;
        }
    }
    let rest = candidate.next().map_or("", |(index, _)| &path[index..]);
    let boundary = rest.chars().next().is_none_or(|first| {
        if windows {
            is_separator(first)
        } else {
            first == '/'
        }
    });
    boundary.then_some(rest)
}

/// Whether two spellings name the same path: verbatim prefix, trailing separators, and (for drive
/// and UNC paths) case and separator kind are ignored.
pub fn same_path(left: &str, right: &str) -> bool {
    let left = trim_separators(&plain_path_str(left));
    let right = trim_separators(&plain_path_str(right));
    path_under(&left, &right).is_some_and(str::is_empty)
}

#[cfg(test)]
#[path = "../tests/unit/plain_path_tests.rs"]
mod tests;

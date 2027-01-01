//! Pure unified-diff parser producing structured hunks and lines.

use aidp_api_types::{DiffHunk, DiffLine, DiffLineKind};
use aidp_core::hunk_header;
use aidp_core::models::constants::hunk_header::{HUNK_END, HUNK_PREFIX};

const NO_NEWLINE_PREFIX: char = '\\';
const BINARY_EXTENSIONS: &[&str] = &[
    "png", "gif", "webp", "jpg", "jpeg", "aseprite", "ase", "psd", "ogg", "wav", "mp3", "mp4",
    "ttf", "otf", "woff2", "dll", "exe", "zip", "fbx", "bin", "pdf",
];

/// True when `path` carries a known binary extension (case-insensitive).
pub fn is_binary_path(path: &str) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    BINARY_EXTENSIONS
        .iter()
        .any(|candidate| ext.eq_ignore_ascii_case(candidate))
}

/// True when a raw git/GitHub patch contains binary diff markers.
pub fn is_binary_patch(patch: &str) -> bool {
    patch
        .lines()
        .any(|line| line.starts_with("Binary files ") || line.starts_with("GIT binary patch"))
}

fn parse_range(raw: &str) -> Option<(u32, u32)> {
    match raw.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((raw.parse().ok()?, 1)),
    }
}

/// Parses `@@ -old[,count] +new[,count] @@...` into `(old_start, old_count, new_start, new_count)`.
pub fn parse_hunk_header(header: &str) -> Option<(u32, u32, u32, u32)> {
    header
        .strip_prefix(HUNK_PREFIX)?
        .contains(HUNK_END)
        .then_some(())?;
    let (left, right) = hunk_header::ranges(header)?;
    let (old_start, old_count) = parse_range(left)?;
    let (new_start, new_count) = parse_range(right)?;
    Some((old_start, old_count, new_start, new_count))
}

/// Parses a unified diff patch string into structured hunks with old/new line numbers.
pub fn parse_unified_diff(patch: &str) -> Vec<DiffHunk> {
    let mut hunks: Vec<DiffHunk> = Vec::new();
    let mut current: Option<DiffHunk> = None;
    let mut old_line = 0u32;
    let mut new_line = 0u32;

    for line in patch.lines() {
        if line.starts_with(HUNK_PREFIX) {
            if let Some(hunk) = current.take() {
                hunks.push(hunk);
            }
            if let Some((os, oc, ns, nc)) = parse_hunk_header(line) {
                old_line = os;
                new_line = ns;
                current = Some(DiffHunk {
                    header: line.to_string(),
                    old_start: os,
                    old_count: oc,
                    new_start: ns,
                    new_count: nc,
                    lines: Vec::new(),
                });
            }
            continue;
        }
        let Some(hunk) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = line.strip_prefix('+') {
            hunk.lines.push(DiffLine {
                kind: DiffLineKind::Add,
                old_line: None,
                new_line: Some(new_line),
                text: rest.to_string(),
            });
            new_line += 1;
        } else if let Some(rest) = line.strip_prefix('-') {
            hunk.lines.push(DiffLine {
                kind: DiffLineKind::Del,
                old_line: Some(old_line),
                new_line: None,
                text: rest.to_string(),
            });
            old_line += 1;
        } else if line.starts_with(NO_NEWLINE_PREFIX) {
            hunk.lines.push(DiffLine {
                kind: DiffLineKind::Note,
                old_line: None,
                new_line: None,
                text: line.to_string(),
            });
        } else {
            let text = line.strip_prefix(' ').unwrap_or(line).to_string();
            hunk.lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: Some(old_line),
                new_line: Some(new_line),
                text,
            });
            old_line += 1;
            new_line += 1;
        }
    }

    if let Some(hunk) = current {
        hunks.push(hunk);
    }
    hunks
}

#[cfg(test)]
#[path = "../tests/unit/diff_parser_tests.rs"]
mod tests;
